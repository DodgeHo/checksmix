//! Reading MMIXAL source files, for every binary that assembles.

use std::fs;
use std::io;
use std::path::Path;

/// Reads a source file, which must be UTF-8. The error for one that is not
/// gives the line and the file offset, counted from 0, of its first bad byte.
pub fn read_source(path: &Path) -> io::Result<String> {
    String::from_utf8(fs::read(path)?).map_err(|err| {
        let offset = err.utf8_error().valid_up_to();
        let bytes = err.as_bytes();
        let line = 1 + bytes[..offset].iter().filter(|&&b| b == b'\n').count();
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "line {line}: byte #{:02X} at offset {offset} is not valid UTF-8",
                bytes[offset]
            ),
        )
    })
}
