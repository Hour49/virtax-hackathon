//! The real side: the `docker` command of this computer.

use super::archive::{TooLong, pack};
use super::pipe::{Pipe, RELAY, Started};
use super::{Connection, Docker, DockerError, Image, NewContainer, NoWay, Pages, Thing, Ways};
use crate::files::below;
use crate::run::Run;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;
use yours_core::Answer;
use yours_core::ids::Hash;

/// On every container. Its value is the `Run`.
const LABEL: &str = "yours-demo";
/// It stays, so that the next start is quick. See `named`.
const IMAGE: &str = "yours-demo/class-app";
/// The files that it is built from. If its Dockerfile wants another one, the build fails and says so.
const BUILT_FROM: [&str; 5] = ["Dockerfile", "config", "lib", "pages", "public"];
/// Where the image has the app.
const FILES: &str = "/var/www/html/";
/// So many of the last lines that Docker said go into an error. A build says all of its steps.
const MOST_LINES: usize = 12;
/// Everybody at a terminal gets its Ctrl-C, and a new `docker` is one of them until it has a group of its own. A
/// signal that hits it there ends it before it has done anything, so it is begun again. But not without end.
const BEGINNINGS: usize = 3;
/// A command that has closed its output ends at once.
const SOON: Duration = Duration::from_secs(1);

/// What every container gets. It keeps no log, or a version could fill the disk of this computer with one.
const CLOSED: [&str; 8] = [
    "--security-opt",
    "no-new-privileges",
    "--cap-drop",
    "ALL",
    "--log-driver",
    "none",
    // With exactly 1, Linux throws a crash dump away. With 0, it still goes to the crash handler of this computer.
    "--ulimit",
    "core=1",
];
/// Four versions with their relays fit into the free memory that the start asks for. Apache begins as root and
/// gives that up, which needs the two capabilities. Docker wants an option for each.
const VERSION: [&str; 14] = [
    "--network",
    "none",
    "--memory",
    "448m",
    "--memory-swap",
    "448m",
    "--cpus",
    "1",
    "--pids-limit",
    "64",
    "--cap-add",
    "SETUID",
    "--cap-add",
    "SETGID",
];
/// Nobody in a version can write on the disk of this computer, not even root, so it can't fill it. What Apache and PHP
/// want to write is in memory, small, and counts as memory of this version. The number of files has a limit too, also of
/// empty ones, and `--shm-size` can't say that. The files of the app are in memory as well, because `docker cp` refuses
/// a container whose disk is closed. Only root may write between them, and the app doesn't run as root.
const IN_MEMORY: [&str; 9] = [
    "--read-only",
    "--tmpfs",
    "/var/www/html:rw,noexec,nosuid,nodev,size=4m,nr_inodes=2000,mode=755",
    "--tmpfs",
    "/tmp:rw,noexec,nosuid,nodev,size=8m,nr_inodes=2000,mode=1777",
    "--tmpfs",
    "/run:rw,noexec,nosuid,nodev,size=1m,nr_inodes=2000,mode=755",
    "--tmpfs",
    "/dev/shm:rw,noexec,nosuid,nodev,size=1m,nr_inodes=2000,mode=1777",
];
/// Takes two archives, one after the other. The folder itself keeps its owner, or the app could swap what is in it.
const UNPACK: [&str; 7] = [
    "tar",
    "--extract",
    "--ignore-zeros",
    "--no-same-owner",
    "--no-overwrite-dir",
    "--directory",
    FILES,
];
/// Only our own code runs in it, and it needs nothing.
const RELAYS: [&str; 13] = [
    "--interactive",
    "--rm",
    "--read-only",
    "--user",
    "65534:65534",
    "--memory",
    "64m",
    "--memory-swap",
    "64m",
    "--cpus",
    "0.5",
    "--pids-limit",
    "8",
];
/// Without the settings of the app, and with its mistakes on the output for errors.
const PHP: [&str; 7] = [
    "-n",
    "-d",
    "display_errors=stderr",
    "-d",
    "memory_limit=48M",
    "-r",
    RELAY,
];

#[derive(Debug, Clone, Copy, Default)]
pub struct Cli;

fn failed(why: impl ToString) -> DockerError {
    let why = why.to_string();
    DockerError::Failed { why }
}

fn command(words: &[&str]) -> Command {
    let mut docker = Command::new("docker");
    docker.args(words);
    docker.stdin(Stdio::null());
    docker.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Ctrl-C reaches the whole group of this program, and Docker has to finish what it began.
    docker.process_group(0);
    docker
}

fn begins(docker: &mut Command) -> Result<Child, DockerError> {
    docker.spawn().map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            failed("there is no `docker` command here")
        } else {
            failed(format!("cannot start `docker`: {error}"))
        }
    })
}

async fn whole(docker: &mut Command, input: Option<&[u8]>) -> Result<Output, DockerError> {
    let mut running = begins(docker)?;
    if let (Some(input), Some(mut to)) = (input, running.stdin.take()) {
        // If it doesn't want the input, its own words say why.
        let _ = to.write_all(input).await;
    }
    running.wait_with_output().await.map_err(failed)
}

/// What it printed, without the line end.
async fn answer(docker: Command, input: Option<&[u8]>) -> Result<String, DockerError> {
    let said = String::from_utf8(output(docker, input).await?).map_err(failed)?;
    Ok(said.trim_end().to_owned())
}

async fn output(mut docker: Command, input: Option<&[u8]>) -> Result<Vec<u8>, DockerError> {
    let mut done = whole(&mut docker, input).await?;
    for _ in 1..BEGINNINGS {
        if done.status.signal().is_some() {
            done = whole(&mut docker, input).await?;
        }
    }
    if done.status.success() {
        return Ok(done.stdout);
    }
    let said = String::from_utf8_lossy(&done.stderr);
    let lines: Vec<_> = said
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        let how = done.status;
        return Err(failed(format!("`docker` ended without a word ({how})")));
    }
    let last = lines.iter().skip(lines.len().saturating_sub(MOST_LINES));
    let last: Vec<_> = last.copied().collect();
    Err(failed(last.join("\n")))
}

async fn docker(words: &[&str]) -> Result<String, DockerError> {
    answer(command(words), None).await
}

async fn version() -> Result<String, DockerError> {
    let version = docker(&["version", "--format", "{{.Server.Version}}"]).await;
    version.map_err(|error| {
        let why = error.to_string();
        DockerError::NoAnswer { why }
    })
}

/// Other files give another name. So no other start, also not one of another checkout, changes what is behind
/// the name that a running demo uses. The ID of an image would not do: each build of the same files gives a new
/// one, and the one before is gone then.
fn named(files: &BTreeMap<String, Vec<u8>>) -> Result<String, TooLong> {
    let hash = Hash::of(&pack(all(files), 0)?);
    Ok(format!("{IMAGE}:{:.12}", hash.as_str()))
}

fn all(files: &BTreeMap<String, Vec<u8>>) -> impl Iterator<Item = (&str, &[u8])> {
    files.iter().map(|(path, bytes)| (&**path, &**bytes))
}

/// In seconds since 1970.
fn now() -> Result<u64, DockerError> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    Ok(now.map_err(failed)?.as_secs())
}

async fn build(folder: &Path) -> Result<Image, DockerError> {
    let files = below(folder, &BUILT_FROM);
    let files = files.map_err(|why| failed(format!("cannot read the school app: {why}")))?;
    let name = named(&files).map_err(failed)?;
    let look = ["image", "inspect", "--format", "{{.Id}}", &name];
    if docker(&look).await.is_ok() {
        return Ok(Image(name));
    }
    // The first time it takes long, and nobody should think that it hangs.
    let _ = writeln!(
        std::io::stderr(),
        "      building the school app. The first time, this downloads PHP and takes some minutes"
    );
    // It gets the same bytes as the name, and not the folder, in which somebody may just be writing.
    let files = pack(all(&files), now()?).map_err(failed)?;
    let mut build = command(&["build", "--quiet", "--tag", &name, "-"]);
    build.stdin(Stdio::piped());
    // The only call that may be broken off: it leaves nothing that anybody has to remove.
    build.kill_on_drop(true);
    answer(build, Some(&files)).await?;
    Ok(Image(name))
}

async fn start(new: &NewContainer) -> Result<Ways, DockerError> {
    let label = format!("{LABEL}={}", new.run);
    let its = [
        "create",
        "--name",
        &new.name,
        "--label",
        &label,
        "--env",
        "APP_DATA_URL=http://127.0.0.1:9000",
    ];
    docker(&[&its[..], &CLOSED, &VERSION, &IN_MEMORY, &[&new.image.0]].concat()).await?;
    let files = all_files(new).await?;
    docker(&["start", &new.name]).await?;
    // Its folders in memory are there only since then. Nobody asks it for a page yet, so none of its code has run.
    let into = ["exec", "--interactive", "--user", "0", &new.name];
    let mut unpack = command(&[&into[..], &UNPACK].concat());
    unpack.stdin(Stdio::piped());
    answer(unpack, Some(&files)).await?;
    relay(new, &label).await
}

/// The app as the image has it, and then what this version has in its place.
async fn all_files(new: &NewContainer) -> Result<Vec<u8>, DockerError> {
    let app = format!("{}:{FILES}.", new.name);
    let mut all = output(command(&["cp", &app, "-"]), None).await?;
    let own = new.files.iter();
    let own = own.map(|file| (file.path.as_str(), &*file.content));
    all.extend(pack(own, now()?).map_err(failed)?);
    Ok(all)
}

/// Our small program in the closed network of this version. It ends when we do, however that is.
async fn relay(new: &NewContainer, label: &str) -> Result<Ways, DockerError> {
    let (name, network) = (
        format!("{}-relay", new.name),
        format!("container:{}", new.name),
    );
    let its = [
        "run",
        "--name",
        &name,
        "--label",
        label,
        "--network",
        &network,
        "--entrypoint",
        "php",
    ];
    let mut docker = command(&[&its[..], &CLOSED, &RELAYS, &[&new.image.0], &PHP].concat());
    docker.stdin(Stdio::piped());
    let started = wired(docker).await?;
    Ok(Ways {
        pages: Arc::new(started.pipe),
        questions: Box::new(started.questions),
        interfaces: started.interfaces,
    })
}

/// Waits until the relay in it listens.
async fn wired(mut docker: Command) -> Result<Started, DockerError> {
    let mut left = BEGINNINGS;
    loop {
        left -= 1;
        let mut running = begins(&mut docker)?;
        let ends = (
            running.stdout.take(),
            running.stdin.take(),
            running.stderr.take(),
        );
        let (Some(from), Some(to), Some(errors)) = ends else {
            return Err(failed("`docker` has no input or output"));
        };
        let why = match Pipe::start(from, to, errors).await {
            Ok(started) => return Ok(started),
            Err(why) => failed(why),
        };
        // One that hangs doesn't end, and then a signal was not the reason.
        let ended = timeout(SOON, running.wait()).await;
        let was_hit = matches!(ended, Ok(Ok(how)) if how.signal().is_some());
        if !was_hit || left == 0 {
            return Err(why);
        }
    }
}

impl Pages for Pipe {
    fn connect(&self) -> Answer<'_, Box<dyn Connection>, NoWay> {
        Box::pin(async move {
            let stream = Self::connect(self).await?;
            Ok(Box::new(stream) as Box<dyn Connection>)
        })
    }
}

/// Their names stand for them: if something stays, a person has to read which it is.
async fn labelled() -> Result<Vec<Thing>, DockerError> {
    let filter = format!("label={LABEL}");
    // As JSON, a label stays on its line whatever is in it.
    let format = format!("{{{{.Names}}}} {{{{json (.Label \"{LABEL}\")}}}}");
    let said = docker(&[
        "ps",
        "--all",
        "--no-trunc",
        "--filter",
        &filter,
        "--format",
        &format,
    ])
    .await?;
    Ok(said.lines().filter_map(thing).collect())
}

/// `None`: the label has a value that is not ours.
fn thing(line: &str) -> Option<Thing> {
    let (id, label) = line.split_once(' ')?;
    let label: String = serde_json::from_str(label).ok()?;
    Some(Thing {
        id: id.to_owned(),
        run: Run::read(&label)?,
    })
}

impl Docker for Cli {
    fn version(&self) -> Answer<'_, String, DockerError> {
        Box::pin(version())
    }

    fn build<'a>(&'a self, folder: &'a Path) -> Answer<'a, Image, DockerError> {
        Box::pin(build(folder))
    }

    fn start<'a>(&'a self, new: &'a NewContainer) -> Answer<'a, Ways, DockerError> {
        Box::pin(start(new))
    }

    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError> {
        Box::pin(labelled())
    }

    fn remove<'a>(&'a self, thing: &'a Thing) -> Answer<'a, (), DockerError> {
        Box::pin(async move {
            docker(&["rm", "--force", "--volumes", &thing.id]).await?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_files_give_the_image_another_name() {
        let name = |files: [(&str, &str); 2]| {
            let files = files.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
            named(&files.into()).unwrap()
        };
        let ours = name([("lib/a.php", "one"), ("lib/b.php", "two")]);
        assert_eq!(ours, name([("lib/b.php", "two"), ("lib/a.php", "one")]));
        for other in [
            [("lib/a.php", "one"), ("lib/b.php", "ten")],
            [("lib/a.php", "one"), ("lib/c.php", "two")],
            [("lib/a.php", "onet"), ("lib/b.php", "wo")],
        ] {
            assert_ne!(name(other), ours, "{other:?}");
        }
    }

    /// A signal ends it before it has done anything, but only the first time.
    fn hit_once(name: &str, then: &str) -> Command {
        let mark = format!("yours-demo-{}-{name}", std::process::id());
        let mark = std::env::temp_dir().join(mark);
        let line = format!("mkdir \"$0\" 2>/dev/null && kill -INT $$; rmdir \"$0\"; {then}");
        let mut docker = Command::new("sh");
        docker.arg("-c").arg(line).arg(mark);
        docker.stdin(Stdio::piped());
        docker.stdout(Stdio::piped()).stderr(Stdio::piped());
        docker
    }

    /// Everybody at a terminal gets its Ctrl-C, and a new `docker` is one of them until it has a group of its own.
    #[tokio::test]
    async fn a_docker_that_ctrl_c_hits_before_it_begins_is_begun_again() {
        let said = answer(hit_once("answer", "cat"), Some(b"with its input")).await;
        assert_eq!(said.as_deref(), Ok("with its input"));
        let listens = "printf 'r\\0\\0\\0\\0\\0\\0\\0\\2lo'; cat";
        let relay = wired(hit_once("relay", listens)).await;
        assert_eq!(relay.map(|its| its.interfaces), Ok(vec!["lo".to_owned()]));
    }

    #[tokio::test]
    async fn a_docker_that_a_signal_always_ends_is_a_failure_that_says_so() {
        let always = || {
            let mut docker = Command::new("sh");
            docker.args(["-c", "kill -INT $$"]);
            docker.stdin(Stdio::piped());
            docker.stdout(Stdio::piped()).stderr(Stdio::piped());
            docker
        };
        let why = answer(always(), None).await.unwrap_err().to_string();
        assert!(why.contains("SIGINT"), "{why}");
        assert!(wired(always()).await.is_err());
    }

    #[test]
    fn only_what_has_a_label_of_ours_is_a_thing_of_ours() {
        let run = Run {
            process: 47,
            started: 11,
        };
        let ours = Thing {
            id: "abc".to_owned(),
            run,
        };
        assert_eq!(thing("abc \"47-11\""), Some(ours));
        for other in [
            "abc \"\"",
            "abc \"mine\"",
            "abc \"47-11\\n\"",
            "abc 47-11",
            "abc",
            "",
        ] {
            assert_eq!(thing(other), None, "{other}");
        }
    }
}
