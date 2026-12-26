#![cfg(feature = "cli")]

use std::path::PathBuf;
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
