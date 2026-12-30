#![cfg(feature = "cli")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

const PAYLOAD: &[u8] = &[
    0x00, 0x01, 0x0D, 0x0A, 0x1A, 0x7F, 0x80, 0xFE, 0xFF, b'c', b'h', b'e', b'c', b'k', b's', b'm',
    b'i', b'x', b'!', b'\n',
];

const SENTINEL_BYTE: u8 = 0xAA;
const FILE_NAME: &str = "payload.bin";

const ERR_CMP: i32 = 16;

static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

/// Removes its directory and contents on drop, including on panic.
struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path =
            std::env::temp_dir().join(format!("checksmix_file_round_trip_{pid}_{id}_{label}"));
        fs::create_dir(&path).unwrap_or_else(|err| {
            panic!("failed to create temp dir {}: {err}", path.display());
        });
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn byte_list(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("#{b:02X}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn round_trip_program() -> String {
    let payload_bytes = byte_list(PAYLOAD);
    let sentinel_bytes = byte_list(&[SENTINEL_BYTE; PAYLOAD.len()]);
    let len = PAYLOAD.len();
    format!(
        "% round_trip.mms -- write, read back, and compare a binary payload.\n\
         \n\
         Handle\tIS\t3\n\
         Len\tIS\t{len}\n\
         \n\
         \tLOC\tData_Segment\n\
         \tGREG\t@\n\
         OpenW\tOCTA\tName,BinaryWrite\n\
         OpenR\tOCTA\tName,BinaryRead\n\
         WrArgs\tOCTA\tPayload,Len\n\
         RdArgs\tOCTA\tReadBuf,Len\n\
         Name\tBYTE\t\"{FILE_NAME}\",0\n\
         Payload\tBYTE\t{payload_bytes}\n\
         ReadBuf\tBYTE\t{sentinel_bytes}\n\
         \n\
         \tLOC\t#100\n\
         Main\tLDA\t$255,OpenW\n\
         \tTRAP\t0,Fopen,Handle\n\
         \tBNZ\t$255,ErrOpenW\n\
         \n\
         \tLDA\t$255,WrArgs\n\
         \tTRAP\t0,Fwrite,Handle\n\
         \tBNZ\t$255,ErrWrite\n\
         \n\
         \tTRAP\t0,Fclose,Handle\n\
         \tBNZ\t$255,ErrCloseW\n\
         \n\
         \tLDA\t$255,OpenR\n\
         \tTRAP\t0,Fopen,Handle\n\
         \tBNZ\t$255,ErrOpenR\n\
         \n\
         \tLDA\t$255,RdArgs\n\
         \tTRAP\t0,Fread,Handle\n\
         \tBNZ\t$255,ErrRead\n\
         \n\
         \tTRAP\t0,Fclose,Handle\n\
         \tBNZ\t$255,ErrCloseR\n\
         \n\
         \tLDA\t$1,Payload\n\
         \tLDA\t$2,ReadBuf\n\
         \tSET\t$3,Len\n\
         Loop\tBZ\t$3,Done\n\
         \tLDBU\t$4,$1,0\n\
         \tLDBU\t$5,$2,0\n\
         \tCMP\t$6,$4,$5\n\
         \tBNZ\t$6,ErrCmp\n\
         \tADD\t$1,$1,1\n\
         \tADD\t$2,$2,1\n\
         \tSUB\t$3,$3,1\n\
         \tJMP\tLoop\n\
         \n\
         Done\tSET\t$255,0\n\
         \tTRAP\t0,Halt,0\n\
         \n\
         ErrOpenW\tSET\t$255,10\n\
         \tTRAP\t0,Halt,0\n\
         ErrWrite\tSET\t$255,11\n\
         \tTRAP\t0,Halt,0\n\
         ErrCloseW\tSET\t$255,12\n\
         \tTRAP\t0,Halt,0\n\
         ErrOpenR\tSET\t$255,13\n\
         \tTRAP\t0,Halt,0\n\
         ErrRead\tSET\t$255,14\n\
         \tTRAP\t0,Halt,0\n\
         ErrCloseR\tSET\t$255,15\n\
         \tTRAP\t0,Halt,0\n\
         ErrCmp\tSET\t$255,{ERR_CMP}\n\
         \tTRAP\t0,Halt,0\n"
    )
}

fn read_and_compare_program() -> String {
    let payload_bytes = byte_list(PAYLOAD);
    let sentinel_bytes = byte_list(&[SENTINEL_BYTE; PAYLOAD.len()]);
    let len = PAYLOAD.len();
    format!(
        "% read_and_compare.mms -- read a binary file and compare to expected bytes.\n\
         \n\
         Handle\tIS\t3\n\
         Len\tIS\t{len}\n\
         \n\
         \tLOC\tData_Segment\n\
         \tGREG\t@\n\
         OpenR\tOCTA\tName,BinaryRead\n\
         RdArgs\tOCTA\tReadBuf,Len\n\
         Name\tBYTE\t\"{FILE_NAME}\",0\n\
         Payload\tBYTE\t{payload_bytes}\n\
         ReadBuf\tBYTE\t{sentinel_bytes}\n\
         \n\
         \tLOC\t#100\n\
         Main\tLDA\t$255,OpenR\n\
         \tTRAP\t0,Fopen,Handle\n\
         \tBNZ\t$255,ErrOpenR\n\
         \n\
         \tLDA\t$255,RdArgs\n\
         \tTRAP\t0,Fread,Handle\n\
         \tBNZ\t$255,ErrRead\n\
         \n\
         \tTRAP\t0,Fclose,Handle\n\
         \tBNZ\t$255,ErrCloseR\n\
         \n\
         \tLDA\t$1,Payload\n\
         \tLDA\t$2,ReadBuf\n\
         \tSET\t$3,Len\n\
         Loop\tBZ\t$3,Done\n\
         \tLDBU\t$4,$1,0\n\
         \tLDBU\t$5,$2,0\n\
         \tCMP\t$6,$4,$5\n\
         \tBNZ\t$6,ErrCmp\n\
         \tADD\t$1,$1,1\n\
         \tADD\t$2,$2,1\n\
         \tSUB\t$3,$3,1\n\
         \tJMP\tLoop\n\
         \n\
         Done\tSET\t$255,0\n\
         \tTRAP\t0,Halt,0\n\
         \n\
         ErrOpenR\tSET\t$255,13\n\
         \tTRAP\t0,Halt,0\n\
         ErrRead\tSET\t$255,14\n\
         \tTRAP\t0,Halt,0\n\
         ErrCloseR\tSET\t$255,15\n\
         \tTRAP\t0,Halt,0\n\
         ErrCmp\tSET\t$255,{ERR_CMP}\n\
         \tTRAP\t0,Halt,0\n"
    )
}

fn run_in_dir(dir: &Path, program_path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_checksmix"))
        .arg("run")
        .arg(program_path)
        .current_dir(dir)
        .stdin(Stdio::null())
        .env_remove("RUST_LOG")
        .output()
        .unwrap()
}

fn assert_halt_stderr(stderr: &[u8], expected_exit_code: i32) {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "expected only the HALT diagnostic line on stderr; got: {text:?}"
    );
    let suffix = format!(", exit code={expected_exit_code}");
    assert!(
        lines[0].starts_with("HALT trap at PC=0x") && lines[0].ends_with(&suffix),
        "unexpected stderr line: {:?}",
        lines[0]
    );
}

#[test]
fn file_write_read_round_trip_matches_exact_bytes() {
    let tmp = TempDirGuard::new("match");
    let program_path = tmp.path().join("round_trip.mms");
    fs::write(&program_path, round_trip_program()).unwrap();

    let out = run_in_dir(tmp.path(), &program_path);
    assert_eq!(
        out.status.code(),
        Some(0),
        "round trip exited {:?}; stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_halt_stderr(&out.stderr, 0);

    let on_disk = fs::read(tmp.path().join(FILE_NAME)).unwrap();
    assert_eq!(on_disk, PAYLOAD);
}

#[test]
fn file_read_compare_detects_corrupted_byte() {
    let tmp = TempDirGuard::new("mismatch");
    let mut corrupted = PAYLOAD.to_vec();
    *corrupted.last_mut().unwrap() ^= 0x01;
    fs::write(tmp.path().join(FILE_NAME), &corrupted).unwrap();

    let program_path = tmp.path().join("read_and_compare.mms");
    fs::write(&program_path, read_and_compare_program()).unwrap();

    let out = run_in_dir(tmp.path(), &program_path);
    assert_eq!(
        out.status.code(),
        Some(ERR_CMP),
        "expected mismatch exit code {ERR_CMP}, got {:?}; stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_halt_stderr(&out.stderr, ERR_CMP);
}
