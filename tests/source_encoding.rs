#![cfg(feature = "cli")]

use checksmix::read_source;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Runs `cmd` on a fixture its tool must refuse, and returns the stderr.
fn rejection(cmd: &mut Command, fixture_name: &str) -> String {
    let out = cmd
        .arg(fixture(fixture_name))
        .stdin(Stdio::null())
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    stderr
}

/// `latin1_comment.mms` holds one bad byte: a Latin-1 e-acute, `#E9`, in the
/// comment on line 3, which starts at offset 31. The valid two-byte i-diaeresis
/// before it makes its byte offset, 43, differ from its character offset, 42.
const BAD_BYTE: &str = "line 3: byte #E9 at offset 43 is not valid UTF-8";

/// Every command that assembles a source file.
fn assembling_commands() -> [(&'static str, Command); 5] {
    let checksmix = |subcommand| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_checksmix"));
        cmd.arg(subcommand);
        cmd
    };
    [
        ("run", checksmix("run")),
        ("check", checksmix("check")),
        ("build", checksmix("build")),
        ("mmixasm", Command::new(env!("CARGO_BIN_EXE_mmixasm"))),
        ("mmixdb", Command::new(env!("CARGO_BIN_EXE_mmixdb"))),
    ]
}

#[test]
fn every_assembling_command_locates_a_byte_that_is_not_utf_8() {
    let path = fixture("latin1_comment.mms");
    let expected = format!("rror reading '{}': {BAD_BYTE}", path.display());
    for (name, mut cmd) in assembling_commands() {
        let stderr = rejection(&mut cmd, "latin1_comment.mms");
        assert!(stderr.contains(&expected), "{name}; stderr: {stderr}");
    }
    assert!(
        !path.with_extension("mmo").exists(),
        "a refused source must leave no object file"
    );
}

#[test]
fn an_included_file_locates_a_byte_that_is_not_utf_8() {
    let expected = format!(
        "cannot read included file '{}': {BAD_BYTE}",
        fixture("latin1_comment.mms").display()
    );
    for (name, mut cmd) in assembling_commands() {
        let stderr = rejection(&mut cmd, "include_latin1_comment.mms");
        assert!(stderr.contains(&expected), "{name}; stderr: {stderr}");
    }
}

const STRAY_RETURN: &str =
    "a carriage return within the line; save the file with LF or CRLF line endings";

fn scratch_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("checksmix_{}_{}", name, std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
fn read_source_keeps_a_carriage_return_that_ends_a_line() {
    let directory = scratch_directory("line_end_returns");
    let path = directory.join("crlf.mms");
    let text = "a\r\nb\r\r\n\r\nc\r\r";
    fs::write(&path, text).unwrap();

    assert_eq!(read_source(&path).unwrap(), text);
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn read_source_refuses_a_carriage_return_within_a_line() {
    let directory = scratch_directory("stray_returns");
    let path = directory.join("stray.mms");
    for (text, line) in [
        ("a\rb\r", 1),
        ("a\r\n\nb\r c\n", 3),
        ("a\r\r b\n", 1),
        ("a\nb\r\tc", 2),
    ] {
        fs::write(&path, text).unwrap();

        let err = read_source(&path).unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{text:?}");
        assert_eq!(
            err.to_string(),
            format!("line {line}: {STRAY_RETURN}"),
            "{text:?}"
        );
    }
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn every_assembling_command_refuses_a_file_with_old_mac_line_endings() {
    let directory = scratch_directory("old_mac_returns");
    let old_mac = "Main SET $1,1\r SET $2,2\r TRAP 0,Halt,0\r";
    fs::write(directory.join("cr.mms"), old_mac).unwrap();
    fs::write(directory.join("root.mms"), " INCLUDE cr.mms\n").unwrap();

    for (input, expected) in [
        (
            "cr.mms",
            format!("rror reading 'cr.mms': line 1: {STRAY_RETURN}"),
        ),
        (
            "root.mms",
            format!("cannot read included file 'cr.mms': line 1: {STRAY_RETURN}"),
        ),
    ] {
        for (name, mut cmd) in assembling_commands() {
            let out = cmd
                .arg(Path::new(input))
                .current_dir(&directory)
                .stdin(Stdio::null())
                .env_remove("RUST_LOG")
                .output()
                .unwrap();

            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(1), "{name} {input}; {stderr}");
            assert!(stderr.contains(&expected), "{name} {input}; {stderr}");
        }
    }
    assert!(!directory.join("cr.mmo").exists());
    assert!(!directory.join("root.mmo").exists());
    fs::remove_dir_all(&directory).unwrap();
}
