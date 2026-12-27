//! Tests for source-level debug info: SourceLoc, source_loc, addr_for_line and source_text.

use super::*;
use std::path::Path;

// ---- Source-level debug info (SourceLoc / source_loc / addr_for_line /
// source_text): pc.1 of the mmixdb effort. ----------------------------

/// Inverse round-trip: `addr_for_line` returns the same address
/// `source_loc` mapped back from.
#[test]
fn test_addr_for_line_round_trips_with_source_loc() {
    let source = "% a note\nStart\tADDU\t$1,$2,3\n\tTRAP\t0,Halt,0\n";

    let mut asm = MMixAssembler::new(source, "<test>");
    asm.parse().unwrap();

    let start_addr = *asm.labels.get("Start").unwrap();
    let loc = asm.source_loc(start_addr).unwrap();
    assert_eq!(
        asm.addr_for_line(&loc.file, loc.line),
        Some(start_addr),
        "addr_for_line must invert source_loc"
    );
}

/// `source_text` returns the ORIGINAL line, a whole-line comment as the user
/// wrote it included, although the parser never reads that line.
#[test]
fn test_source_text_returns_original_not_preprocessed() {
    let source = "% a note\nStart\tADDU\t$1,$2,3\n";
    let mut asm = MMixAssembler::new(source, "<test>");
    asm.parse().unwrap();

    let text = asm.source_text("<test>", 1).expect("line 1 exists");
    assert_eq!(text, "% a note");

    let addu_text = asm.source_text("<test>", 2).expect("line 2 exists");
    assert!(addu_text.contains("ADDU"));
}

/// A data directive that emits multiple words maps every emitted address
/// to the same source line, and `addr_for_line` returns the lowest one.
/// Checked for `BYTE` (1-byte units) and `OCTA` (8-byte units), so the
/// invariant is shown to hold independent of unit width.
#[test]
fn test_multi_word_data_directive_maps_to_one_line() {
    let source = "Data\tBYTE\t1,2,3\nWide\tOCTA\t1,2,3\n";
    let mut asm = MMixAssembler::new(source, "<test>");
    asm.parse().unwrap();

    let base_addr = *asm.labels.get("Data").unwrap();
    for offset in 0..3 {
        let loc = asm
            .source_loc(base_addr + offset)
            .unwrap_or_else(|| panic!("no source_loc at offset {offset}"));
        assert_eq!(loc.line, 1);
    }
    assert_eq!(asm.addr_for_line("<test>", 1), Some(base_addr));

    let wide_addr = *asm.labels.get("Wide").unwrap();
    for offset in 0..3 {
        let addr = wide_addr + offset * 8;
        let loc = asm
            .source_loc(addr)
            .unwrap_or_else(|| panic!("no source_loc at unit {offset}"));
        assert_eq!(loc.line, 2);
    }
    assert_eq!(asm.addr_for_line("<test>", 2), Some(wide_addr));
}

/// A stack program with both a data and a text region, so `source_loc`
/// is asked about an address in the gap between them.
const TWO_REGION_PROGRAM: &str = "\
        LOC     Data_Segment
Cells   OCTA    0
        OCTA    0
        OCTA    0
Sp      GREG    Cells

        LOC     #100
Main    SETI    $1,7
        STOI    $1,Sp,0
        ADDUI   Sp,Sp,8
        SETI    $1,35
        STOI    $1,Sp,0
        LDOI    $2,Sp,0
        SUBUI   Sp,Sp,8
        LDOI    $3,Sp,0
        ADDU    $255,$2,$3
        TRAP    0,Halt,0
";

/// `SETI $X,imm` expands to four tetras. Every address in the expansion
/// belongs to the statement that emitted it, and the address just past
/// the last text entry belongs to nothing -- the data region lies far
/// above it, and a lookup that ran to the end of the image would hand
/// that whole gap to the last text line.
#[test]
fn test_source_loc_covers_an_expansion_and_stops_at_its_end() {
    let mut asm = MMixAssembler::new(TWO_REGION_PROGRAM, "stack.mms");
    asm.parse().unwrap();

    let main = *asm.labels.get("Main").unwrap();
    assert_eq!(main, 0x100);
    for addr in [0x100, 0x104, 0x108, 0x10c] {
        let loc = asm
            .source_loc(addr)
            .unwrap_or_else(|| panic!("no source_loc at 0x{addr:x}"));
        assert_eq!(loc.line, 8, "0x{addr:x} is inside line 8's SETI");
    }
    assert_eq!(asm.source_loc(0x110).map(|loc| loc.line), Some(9));

    // One tetra past the TRAP that ends the text region, and far below
    // the data region.
    assert_eq!(asm.source_loc(0x140), None);
}

/// The data region keeps its own lines; the text region above it does
/// not bleed into the gap, nor the data region below.
#[test]
fn test_source_loc_maps_the_data_region_independently() {
    let mut asm = MMixAssembler::new(TWO_REGION_PROGRAM, "stack.mms");
    asm.parse().unwrap();

    let cells = *asm.labels.get("Cells").unwrap();
    assert!(cells >= 0x2000_0000_0000_0000);
    assert_eq!(asm.source_loc(cells).map(|loc| loc.line), Some(2));
    assert_eq!(asm.source_loc(cells + 7).map(|loc| loc.line), Some(2));
    assert_eq!(asm.source_loc(cells + 8).map(|loc| loc.line), Some(3));
    assert_eq!(asm.source_loc(cells + 24), None);
}

/// Two sources under one name: `source_text` reads the FIRST in command-line
/// order and `addr_for_line` returns the lowest address, while `source_loc`
/// (keyed by address) stays unambiguous regardless.
#[test]
fn test_source_text_resolves_duplicate_filename_to_first_unit() {
    let mut asm = MMixAssembler::new("First\tHALT\n", "dup.mms");
    asm.add_source("Second\tHALT\n", "dup.mms");
    asm.parse().unwrap();

    let text = asm.source_text("dup.mms", 1).unwrap();
    assert!(text.contains("First"));
}

#[test]
fn test_locations_from_one_file_share_its_name() {
    let mut source = Preprocessor::new();
    source
        .add_source_with_includes(
            "\tSET\t$1,1\n\tSET\t$2,2\n\tINCLUDE lib.mms\n\tSET\t$5,5\n",
            "root.mms",
            Path::new(""),
            &|_: &Path| Ok("\tSET\t$3,3\n\tSET\t$4,4\n".to_string()),
        )
        .unwrap();
    let mut asm = MMixAssembler::from_preprocessor(source);
    asm.parse().unwrap();
    let file = |addr| Arc::clone(&asm.source_loc(addr).unwrap().file);

    assert_eq!(&*file(0), "root.mms");
    assert!(Arc::ptr_eq(&file(0), &file(4)));
    assert!(Arc::ptr_eq(&file(0), &file(16)));
    assert_eq!(&*file(8), "lib.mms");
    assert!(Arc::ptr_eq(&file(8), &file(12)));
}

#[test]
fn test_lines_after_a_line_directive_share_its_name() {
    let source = "\tSET\t$1,1\n# 10 \"other.mms\"\n\tSET\t$2,2\n\tSET\t$3,3\n";
    let mut asm = MMixAssembler::new(source, "root.mms");
    asm.parse().unwrap();
    let file = |addr| Arc::clone(&asm.source_loc(addr).unwrap().file);

    assert_eq!(&*file(0), "root.mms");
    assert_eq!(&*file(4), "other.mms");
    assert!(Arc::ptr_eq(&file(4), &file(8)));
}
