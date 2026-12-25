//! Files as a tar for `docker`, so that no folder of this computer is inside a container.

const BLOCK: usize = 512;

/// A path that is too long for the plain format. No file of the app has one.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the path {0} is too long for an archive")]
pub(super) struct TooLong(String);

/// `time`: when they were written, in seconds since 1970. With 0, as archives often have it, PHP refuses the
/// files, and the app answers 503.
pub(super) fn pack<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    time: u64,
) -> Result<Vec<u8>, TooLong> {
    let mut tar = Vec::new();
    for (path, content) in files {
        tar.extend(head(path, content.len(), time)?);
        tar.extend(content);
        tar.resize(tar.len().next_multiple_of(BLOCK), 0);
    }
    // Two empty blocks are its end.
    tar.resize(tar.len() + 2 * BLOCK, 0);
    Ok(tar)
}

/// The block before a file: fields of a fixed length, and numbers in base 8. Everybody may read the file, and
/// only root may write it.
fn head(path: &str, size: usize, time: u64) -> Result<Vec<u8>, TooLong> {
    if path.len() > 100 {
        return Err(TooLong(path.to_owned()));
    }
    let mut before = path.as_bytes().to_vec();
    before.resize(100, 0);
    let (mode, root) = (format!("{:07o}", 0o644), format!("{:07o}", 0));
    let (size, time) = (format!("{size:011o}"), format!("{time:011o}"));
    for number in [&mode, &root, &root, &size, &time] {
        before.extend(number.bytes());
        before.push(0);
    }
    // A plain file, no link, and the name of the format.
    let mut after = b"0".to_vec();
    after.resize(101, 0);
    after.extend(b"ustar\x0000");
    after.resize(BLOCK - before.len() - 8, 0);
    // The sum counts its own eight places as spaces.
    let bytes = before.iter().chain(&after).map(|byte| u32::from(*byte));
    let sum = bytes.sum::<u32>() + 8 * u32::from(b' ');
    Ok([before, format!("{sum:06o}\0 ").into(), after].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    /// What the tar of this computer reads in it.
    fn listed(tar: &[u8], words: &[&str]) -> String {
        let mut reader = Command::new("tar");
        reader.args(words).env("TZ", "UTC").env("LC_ALL", "C");
        reader.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut reader = reader.spawn().unwrap();
        reader.stdin.take().unwrap().write_all(tar).unwrap();
        let done = reader.wait_with_output().unwrap();
        assert!(done.status.success());
        String::from_utf8(done.stdout).unwrap()
    }

    /// The time is what the app needs. Without it, every version answers 503.
    #[test]
    fn another_program_reads_the_files_with_their_time() {
        let files = [
            ("pages/a.php", "<?php echo 'Mără';\n".as_bytes()),
            ("public/app.css", &[b'x'; BLOCK]),
        ];
        let tar = pack(files, 1_798_027_200).unwrap();
        assert_eq!(tar.len() % BLOCK, 0);
        let list = listed(
            &tar,
            &["--list", "--verbose", "--numeric-owner", "--file=-"],
        );
        let words = list.lines().map(|line| {
            let words = line.split_whitespace();
            words.collect::<Vec<_>>().join(" ")
        });
        let wanted = [
            "-rw-r--r-- 0/0 21 2026-12-23 12:00 pages/a.php",
            "-rw-r--r-- 0/0 512 2026-12-23 12:00 public/app.css",
        ];
        assert_eq!(words.collect::<Vec<_>>(), wanted);
        let content = listed(&tar, &["--extract", "--to-stdout", "--file=-"]);
        assert_eq!(
            content,
            format!("<?php echo 'Mără';\n{}", "x".repeat(BLOCK))
        );
    }

    #[test]
    fn a_path_that_does_not_fit_is_not_cut() {
        let long = format!("pages/{}.php", "a".repeat(100));
        assert_eq!(pack([(&*long, &b""[..])], 1), Err(TooLong(long.clone())));
    }
}
