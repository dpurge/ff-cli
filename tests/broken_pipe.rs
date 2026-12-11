use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const ENTRY_COUNT: usize = 50_000;

/// A scratch directory under the system temp dir, removed on drop (also when a test fails).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ff-cli-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_large_vocabulary(dir: &TempDir) {
    let mut text = String::from(
        "document: big\ntype: vocabulary\ndata:\n  language: eng\n  script: latn\n\n=== s01 ===\n",
    );
    for number in 0..ENTRY_COUNT {
        writeln!(text, "word{number} = slowo{number}").unwrap();
    }
    fs::write(dir.0.join("big.ff"), text).unwrap();
}

/// Reads one line of stdout, closes the pipe and returns (exit code, stderr).
fn read_one_line_then_close(args: &[&str], dir: &TempDir) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ff"))
        .args(args)
        .arg("--path")
        .arg(&dir.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run ff");
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first_line = String::new();
    stdout.read_line(&mut first_line).unwrap();
    assert!(!first_line.is_empty(), "ff printed nothing");
    drop(stdout);
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    let status = child.wait().unwrap();
    (status.code(), stderr)
}

#[test]
fn list_vocabulary_ends_quietly_when_the_reader_closes_the_pipe() {
    let dir = TempDir::new("broken-pipe-list");
    write_large_vocabulary(&dir);

    let (code, stderr) = read_one_line_then_close(&["list", "vocabulary"], &dir);

    assert_eq!(stderr, "");
    assert_eq!(code, Some(0));
}

#[test]
fn check_ends_quietly_when_the_reader_closes_the_pipe() {
    let dir = TempDir::new("broken-pipe-check");
    write_large_vocabulary(&dir);
    // Lines without ` = ` make `check` print one warning each, enough to fill the pipe.
    let text = fs::read_to_string(dir.0.join("big.ff"))
        .unwrap()
        .replace(" = ", " ");
    fs::write(dir.0.join("big.ff"), text).unwrap();

    let (code, stderr) = read_one_line_then_close(&["check"], &dir);

    assert_eq!(stderr, "");
    assert_eq!(code, Some(0));
}

#[test]
fn export_ends_quietly_when_the_reader_closes_the_pipe() {
    let dir = TempDir::new("broken-pipe-export");
    write_large_vocabulary(&dir);

    let (code, stderr) = read_one_line_then_close(&["export", "vocabulary", "big"], &dir);

    // Only the identification line; a broken pipe adds no error text.
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.starts_with("exporting vocabulary big "), "{stderr}");
    assert_eq!(code, Some(0));
}
