use std::path::PathBuf;
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_hexview"))
}

fn run(args: &[&str]) -> (String, String, i32) {
    let output = Command::new(binary()).args(args).output().expect("runs");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap_or(-1),
    )
}

fn fixture(name: &str, contents: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("hexview-test-{name}"));
    std::fs::write(&path, contents).expect("write fixture");
    path
}

#[test]
fn dumps_a_file() {
    let path = fixture("dump", b"hello world");
    let (stdout, _, code) = run(&[path.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(stdout.contains("68 65 6c 6c 6f"), "got: {stdout}");
    assert!(stdout.contains("|hello world     |"), "got: {stdout}");
    std::fs::remove_file(path).ok();
}

#[test]
fn honours_skip_and_length() {
    let path = fixture("skip", b"0123456789");
    let (stdout, _, code) = run(&[path.to_str().unwrap(), "--skip", "4", "--length", "3"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("34 35 36"), "got: {stdout}");
    assert!(!stdout.contains("37"), "read past --length: {stdout}");
    assert!(
        stdout.starts_with("00000004"),
        "offset should keep the file position: {stdout}"
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn searches_for_text_and_reports_offsets() {
    let path = fixture("search-text", b"xxxneedlexxxneedle");
    let (stdout, _, code) = run(&["search", path.to_str().unwrap(), "--text", "needle"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim().lines().count(), 2);
    assert!(stdout.contains("0x00000003"));
    assert!(stdout.contains("0x0000000c"));
    std::fs::remove_file(path).ok();
}

#[test]
fn searches_for_hex_bytes() {
    let path = fixture("search-hex", &[0x00, 0xde, 0xad, 0xbe, 0xef, 0x00]);
    let (stdout, _, code) = run(&["search", path.to_str().unwrap(), "--hex", "de ad be ef"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("0x00000001"));
    std::fs::remove_file(path).ok();
}

#[test]
fn a_miss_exits_one() {
    let path = fixture("miss", b"nothing here");
    let (stdout, stderr, code) = run(&["search", path.to_str().unwrap(), "--text", "absent"]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    assert!(stderr.contains("no match"));
    std::fs::remove_file(path).ok();
}

#[test]
fn diff_of_identical_files_exits_zero() {
    let left = fixture("same-a", b"identical contents");
    let right = fixture("same-b", b"identical contents");
    let (stdout, _, code) = run(&["diff", left.to_str().unwrap(), right.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(stdout.contains("identical"));
    std::fs::remove_file(left).ok();
    std::fs::remove_file(right).ok();
}

#[test]
fn diff_shows_ranges_and_exits_one() {
    let left = fixture("diff-a", b"abcdef");
    let right = fixture("diff-b", b"abXYef");
    let (stdout, _, code) = run(&["diff", left.to_str().unwrap(), right.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        stdout.contains("1 range(s), 2 byte(s) differ"),
        "got: {stdout}"
    );
    assert!(stdout.contains("left   63 64"), "got: {stdout}");
    assert!(stdout.contains("right  58 59"), "got: {stdout}");
    std::fs::remove_file(left).ok();
    std::fs::remove_file(right).ok();
}

#[test]
fn missing_file_is_reported() {
    let (_, stderr, code) = run(&["/nonexistent/hexview-test"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("cannot read"));
}

#[test]
fn width_changes_the_line_length() {
    let path = fixture("width", &[0x41; 8]);
    let (stdout, _, code) = run(&[path.to_str().unwrap(), "--width", "4"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.lines().count(), 2);
    std::fs::remove_file(path).ok();
}
