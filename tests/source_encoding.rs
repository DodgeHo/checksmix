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
/// comment on line 3, which starts at offset 31.
const BAD_BYTE: &str = "line 3: byte #E9 at offset 36 is not valid UTF-8";

#[test]
fn every_assembling_command_locates_a_byte_that_is_not_utf_8() {
    let checksmix = env!("CARGO_BIN_EXE_checksmix");
    let path = fixture("latin1_comment.mms");
    let expected = format!("rror reading '{}': {BAD_BYTE}", path.display());
    for (name, cmd) in [
        ("run", Command::new(checksmix).arg("run")),
        ("check", Command::new(checksmix).arg("check")),
        ("build", Command::new(checksmix).arg("build")),
        ("mmixasm", &mut Command::new(env!("CARGO_BIN_EXE_mmixasm"))),
        ("mmixdb", &mut Command::new(env!("CARGO_BIN_EXE_mmixdb"))),
    ] {
        let stderr = rejection(cmd, "latin1_comment.mms");
        assert!(stderr.contains(&expected), "{name}; stderr: {stderr}");
    }
    assert!(
        !path.with_extension("mmo").exists(),
        "a refused source must leave no object file"
    );
}

#[test]
fn an_included_file_locates_a_byte_that_is_not_utf_8() {
    let mut check = Command::new(env!("CARGO_BIN_EXE_checksmix"));
    let stderr = rejection(check.arg("check"), "include_latin1_comment.mms");
    let expected = format!(
        "cannot read included file '{}': {BAD_BYTE}",
        fixture("latin1_comment.mms").display()
    );
    assert!(stderr.contains(&expected), "stderr: {stderr}");
}
