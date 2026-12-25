//! Containers in place of what runs in the machines. Each name begins with the one of the run, so that
//! `whole-update.sh` finds what is left.

use std::ffi::OsStr;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::time::sleep;

/// The folder with the data of a database, and the one around it.
const DATA: &str = "/var/lib/postgresql/ours";
const AROUND_IT: &str = "/var/lib/postgresql";

/// What a database had on its disk at one moment: the folder with its data, as an archive.
pub type Disk = Arc<Vec<u8>>;

/// `docker` with these words, and what it writes out.
pub fn run(words: &[impl AsRef<OsStr>]) -> Result<Vec<u8>, String> {
    let done = Command::new("docker").args(words).output().unwrap();
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into_owned());
    }
    Ok(done.stdout)
}

/// The same, for somebody who waits. What it says is trimmed.
async fn docker(words: Vec<String>) -> Result<String, String> {
    let done = tokio::task::spawn_blocking(move || run(&words));
    let said = done.await.unwrap()?;
    Ok(String::from_utf8(said).unwrap().trim().to_owned())
}

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|word| (*word).to_owned()).collect()
}

pub struct Docker {
    /// The name of the run, and of its network.
    run: String,
    /// Where the apps find "data".
    gateway: String,
    number: AtomicUsize,
    /// How long a database stood still for a point, at most.
    pub longest_still: Arc<Mutex<Duration>>,
}

#[derive(Debug, Clone)]
pub struct Container {
    pub name: String,
    pub address: String,
}

impl Docker {
    pub fn new(run: String, gateway: String) -> Arc<Self> {
        Arc::new(Self {
            run,
            gateway,
            number: AtomicUsize::new(0),
            longest_still: Arc::default(),
        })
    }

    pub async fn create(&self, image: &str) -> Container {
        let number = self.number.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{number}", self.run);
        let data = format!("data:{}", self.gateway);
        let made = words(&["create", "--name", &name, "--network", &self.run]);
        let made = [made, words(&["--memory", "256m", "--add-host", &data])].concat();
        docker([made, words(&[image])].concat()).await.unwrap();
        Container {
            name,
            address: String::new(),
        }
    }

    pub async fn copy_in(&self, container: &Container, folder: &str, to: &str) {
        let to = format!("{}:{to}", container.name);
        docker(words(&["cp", folder, &to])).await.unwrap();
    }

    /// Returns when this command works inside.
    pub async fn start(&self, mut container: Container, works: &[&str]) -> Container {
        let name = container.name.clone();
        docker(words(&["start", &name])).await.unwrap();
        let address = "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}";
        let address = docker(words(&["inspect", "-f", address, &name])).await;
        container.address = address.unwrap();
        // Mostly a second. A busy computer can take much longer.
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(90) {
            let asked = [words(&["exec", &name]), words(works)].concat();
            if docker(asked).await.is_ok() {
                return container;
            }
            sleep(Duration::from_millis(50)).await;
        }
        panic!("{name} does not start")
    }

    /// Everything that is on the disk of this database now, as after a power cut. The container stands still only while
    /// its data goes into memory. `docker commit` writes to the disk meanwhile, and on a busy computer that took 7
    /// seconds and more. After 5, Postgres ends whoever is in the middle of a transaction, and a visitor gets an error
    /// (`stands-still.sh`). On virtax a client waited 0.18 seconds at most.
    pub async fn disk_of(&self, container: &Container) -> Disk {
        let (name, longest) = (container.name.clone(), self.longest_still.clone());
        // All of it on a thread of its own, so that the container goes on also if nobody waits for the point any more.
        let copy = tokio::task::spawn_blocking(move || {
            let since = Instant::now();
            run(&["pause", &name]).unwrap();
            let disk = run(&["cp", "-a", &format!("{name}:{DATA}"), "-"]);
            // Fails if it did not stand still until now.
            run(&["unpause", &name]).unwrap();
            let still = since.elapsed();
            println!("{name} stood still for a point: {} ms", still.as_millis());
            let mut longest = longest.lock().unwrap();
            *longest = still.max(*longest);
            disk
        });
        Arc::new(copy.await.unwrap().unwrap())
    }

    /// Before the container starts. Its image has no data of its own.
    pub async fn gets_disk(&self, container: &Container, disk: Disk) {
        let to = format!("{}:{AROUND_IT}", container.name);
        let copy = tokio::task::spawn_blocking(move || {
            let copy = Command::new("docker")
                .args(["cp", "-a", "-", &to])
                .stdin(Stdio::piped())
                .spawn();
            let mut copy = copy.unwrap();
            // Ends its input too.
            copy.stdin.take().unwrap().write_all(&disk).unwrap();
            assert!(copy.wait().unwrap().success(), "no data in {to}");
        });
        copy.await.unwrap();
    }

    pub async fn remove(&self, container: &Container) {
        docker(words(&["rm", "-fv", &container.name]))
            .await
            .unwrap();
    }
}
