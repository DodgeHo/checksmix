//! The specification of how the assembler ends a statement and reads a comment.
//! A document that disagrees with this file is wrong.
//!
//! 1. A line whose first nonblank character is not an ASCII letter, a digit, `:`
//!    or `_` is a comment.
//! 2. The statement ends at the first blank after its operands. The rest of the
//!    line is a comment, whatever it holds, `;` included. After a label that has
//!    no operation, text that cannot be read as an operation or an operand is a
//!    comment, as in `Loop // top`.
//! 3. A `;` straight after the operands, blanks allowed, starts another
//!    statement. A `;` where a statement should start opens a comment.
//! 4. An operator with blanks on both sides continues the expression. `%` and
//!    `//` never do; after a blank they open a comment.
//! 5. When rule 4 meets a name with words after it, a defined name is part of
//!    the expression and an undefined one opens a comment. Both warn.
//!    Parentheses settle it without a warning. A `(` that opens no complete
//!    expression opens a comment too, with a warning, even when unary operators
//!    touch it. So does any other operator between blanks that no operand
//!    follows.
//!
//! "Words after it" means the next nonblank character after the name is
//! alphanumeric or `_`.
//!
//! Rules 1 to 3 are Knuth's (*The Art of Computer Programming*, volume 1,
//! fascicle 1, §1.3.2′). Rules 4 and 5 are checksmix's own.
//!
//! Each row is a line and its outcome. The assembler reads the line after a
//! prelude that defines `Base` as 100, `a` as 12 and `b` as 5 and sets the
//! location to `#100`.

use Outcome::{Fails, Is, Warns};
use checksmix::{MMixAssembler, MmoDecoder};
use std::collections::BTreeMap;

const PRELUDE: &str = "Base IS 100\na IS 12\nb IS 5\n LOC #100\n";

const LOAD_ADDRESS: u64 = 0x100;

const SET_1_5_THEN_SET_2_6: &[u8] = &[0xe3, 1, 0, 5, 0xe3, 2, 0, 6];

const IN_EXPRESSION: &str = "is read as part of the expression";

const IN_COMMENT: &str = "is read as a comment";

/// The bytes of `SET $1,n`.
macro_rules! set1 {
    ($n:literal) => {
        &[0xe3, 0x01, 0x00, $n]
    };
}

#[derive(Debug)]
enum Outcome {
    /// Assembles to exactly these bytes, with no warning.
    Is(&'static [u8]),
    /// Assembles to these bytes, with one warning that holds the text.
    Warns(&'static [u8], &'static str),
    /// Fails with an error that holds the text.
    Fails(&'static str),
}

/// The bytes `line` loads at `#100` and above and the warnings it raises, or
/// the error it reports.
fn assemble(line: &str) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut assembler = MMixAssembler::new(&format!("{PRELUDE}{line}\n"), "<row>");
    assembler.parse()?;
    let warnings = assembler.warnings().to_vec();
    if assembler.is_empty() {
        return Ok((Vec::new(), warnings));
    }
    let mut loaded = BTreeMap::new();
    MmoDecoder::new(assembler.generate_object_code()).decode(|address, byte| {
        if address >= LOAD_ADDRESS {
            loaded.insert(address, byte);
        }
    })?;
    Ok((loaded.into_values().collect(), warnings))
}

/// `bytes` as the loader places them, the last tetra filled with zeros.
fn whole_tetras(bytes: &[u8]) -> Vec<u8> {
    let mut filled = bytes.to_vec();
    filled.resize(bytes.len().next_multiple_of(4), 0);
    filled
}

fn fault(line: &str, expected: &Outcome) -> Option<String> {
    let actual = assemble(line);
    let holds = match (expected, &actual) {
        (Is(bytes), Ok((loaded, warnings))) => {
            *loaded == whole_tetras(bytes) && warnings.is_empty()
        }
        (Warns(bytes, text), Ok((loaded, warnings))) => {
            *loaded == whole_tetras(bytes)
                && matches!(warnings.as_slice(), [warning] if warning.contains(text))
        }
        (Fails(text), Err(error)) => error.contains(text),
        _ => false,
    };
    (!holds).then(|| format!("{line:?}: expected {expected:x?}, got {actual:x?}"))
}

#[track_caller]
fn check(rows: &[(&str, Outcome)]) {
    let faults: Vec<String> = rows
        .iter()
        .filter_map(|(line, expected)| fault(line, expected))
        .collect();
    assert!(faults.is_empty(), "\n{}\n", faults.join("\n"));
}

#[test]
fn a_line_that_opens_with_punctuation_is_a_comment() {
    check(&[
        ("% a comment", Is(&[])),
        ("// a comment", Is(&[])),
        ("/* a comment */", Is(&[])),
        ("; a comment", Is(&[])),
        ("# a comment", Is(&[])),
        ("* a comment", Is(&[])),
        ("  % a comment", Is(&[])),
        ("  // a comment", Is(&[])),
        ("  /* a comment */", Is(&[])),
        ("  ; a comment", Is(&[])),
        ("  # a comment", Is(&[])),
        ("  * a comment", Is(&[])),
        ("; SET $1,5", Is(&[])),
        ("  ; SET $1,5", Is(&[])),
        ("  // a comment; SET $1,5", Is(&[])),
        ("  - a comment", Is(&[])),
    ]);
}

#[test]
fn the_rest_of_the_line_after_a_statement_is_a_comment() {
    check(&[
        (" SET $1,5 load five", Is(set1!(5))),
        ("Loop // top of loop\n SET $1,5", Is(set1!(5))),
        ("Loop -- top; SET $2,6\n SET $1,5", Is(set1!(5))),
        ("Loop: * top\n SET $1,5", Is(set1!(5))),
        ("Loop // top\n SET $1,Loop", Is(&[0xe3, 1, 1, 0])),
        ("Loop # top\n SET $1,5", Is(set1!(5))),
        ("Loop = top\n SET $1,5", Is(set1!(5))),
        ("Loop=top", Fails("unknown operation: Loop=top")),
        ("SETX $1,5", Fails("unknown operation: SETX $1,5")),
        ("BYTEX \"abc\"", Fails("unknown operation: BYTEX")),
        ("JMPX -5", Fails("unknown operation: JMPX -5")),
        ("JMPX -(5", Fails("syntax error")),
        ("BYTEX -\"abc\"", Fails("unknown operation: BYTEX")),
        ("IS // five", Fails("unknown operation: IS // five")),
        ("JMPX @", Fails("unknown operation: JMPX @")),
        ("JMPX #100", Fails("unknown operation: JMPX #100")),
        (
            "Loop (see below)",
            Fails("unknown operation: Loop (see below)"),
        ),
        ("2H * note\n SET $1,5", Is(set1!(5))),
        ("SETUP - note\n SET $1,5", Is(set1!(5))),
        ("SET:top // top\n SET $1,5", Is(set1!(5))),
        (" SET $1,5; Loop // top", Is(set1!(5))),
        ("Foo bar", Fails("unknown operation: Foo bar")),
        ("Loop 5 apples", Fails("unknown operation: Loop 5 apples")),
        (" Loop // top", Fails("unknown operation: Loop // top")),
        ("SET // load five", Fails("syntax error")),
        ("BYTE - five", Fails("unknown operation: BYTE - five")),
        ("LOC // five", Fails("syntax error")),
        ("SAVE // five", Fails("syntax error")),
        ("SET $1,(5", Fails("unterminated group")),
        ("ADD (3,4", Fails("unterminated group")),
        (" SET $1,5 % load five", Is(set1!(5))),
        (" SET $1,5 // load five", Is(set1!(5))),
        (" SET $1,5 /* load five */", Is(set1!(5))),
        (" SET $1,5 # load five", Is(set1!(5))),
        (" SET $1,5 -- load five", Is(set1!(5))),
        (" SET $1,5 3 apples", Is(set1!(5))),
        (" SET $1,5 &Base", Is(set1!(5))),
        (" SET $1,5 *Base", Is(set1!(5))),
        (" SET $1,5 -and this & that", Is(set1!(5))),
        (" SET $1, Base", Is(set1!(100))),
        (" SET $1, Base are belong to us", Is(set1!(100))),
        (" SET $1,5 load five; SET $2,6", Is(set1!(5))),
        (" SET $1,5 % load five; SET $2,6", Is(set1!(5))),
        (" SET $1,5 // load five; SET $2,6", Is(set1!(5))),
        (" BYTE \"a;b % c // d\" text", Is(b"a;b % c // d")),
        (" MIX ; MMIX", Fails("unknown operation: MIX")),
        (" MIXX & MMIX", Fails("unknown operation: MIXX")),
        (" TRAP 0,Halt,0 2 apples", Is(&[0, 0, 0, 0])),
        (" SWYM 1 2", Is(&[0xfd, 0, 0, 1])),
        (
            " SET $1,5\"text\"",
            Fails("must be separated from the statement by a blank"),
        ),
    ]);
}

#[test]
fn a_semicolon_after_the_operands_starts_a_statement() {
    check(&[
        (" SET $1,5; SET $2,6", Is(SET_1_5_THEN_SET_2_6)),
        (" SET $1,5 ; SET $2,6", Is(SET_1_5_THEN_SET_2_6)),
        (" SET $1,5; SET $2,6 words", Is(SET_1_5_THEN_SET_2_6)),
        ("x SET $1,5;y SET $2,6", Is(SET_1_5_THEN_SET_2_6)),
        (" SET $1,5 ;; load five", Is(set1!(5))),
        (" SET $1,5 ;; SET $2,6", Is(set1!(5))),
        (" SET $1,5 ; % load five", Is(set1!(5))),
        (
            " SET $1,5 ; load five",
            Fails("unknown operation: load five"),
        ),
        (" SET $1,5; // load five", Is(set1!(5))),
        (" SET $1,5; # load five", Is(set1!(5))),
        (" SET $1,5;9foo", Fails("unknown operation: 9foo")),
        (" SET $1,5;:", Fails("unknown operation: :")),
    ]);
}

#[test]
fn an_operator_between_blanks_continues_the_expression() {
    check(&[
        (" SET $1,5*5", Is(set1!(25))),
        (" SET $1,5 * 5", Is(set1!(25))),
        (" SET $1,2 + 3 * 4", Is(set1!(14))),
        (" SET $1,20 - 5 - 3", Is(set1!(12))),
        (" SET $1, a - b", Is(set1!(7))),
        (" SET $1, 5 & Base", Is(set1!(4))),
        (" SET $1, 5 * Base", Is(&[0xe3, 1, 1, 0xf4])),
        (" SET $1, 5 * 5 / 5 & Base", Is(set1!(4))),
        (" SET $1, 5 & Base # a comment", Is(set1!(4))),
        (
            " SET $1, 5 & Base; SET $2,6",
            Is(&[0xe3, 1, 0, 4, 0xe3, 2, 0, 6]),
        ),
        (" BYTE 1 + 2, 7,0,0", Is(&[3, 7, 0, 0])),
        (" SET $1,5%3", Is(set1!(2))),
        (" SET $1,5 % 3", Is(set1!(5))),
        (" SET $1,5 // 3", Is(set1!(5))),
        (
            " SET $1, 5 * 5 + 100 / (2 & 38) - -100 * 3 and this is a comment & this too",
            Is(&[0xe3, 1, 1, 0x77]),
        ),
        (
            " SET $1, 5 * 5 + 100 / (2 & 38) - -100 * 3 -and this is a comment & this too",
            Is(&[0xe3, 1, 1, 0x77]),
        ),
        (
            " SET $1, (5 * 5 + 100 / (2 & 38) - -100 * 3) and this is a comment",
            Is(&[0xe3, 1, 1, 0x77]),
        ),
        (" SET $1, 5 * Bsae", Fails("Undefined symbol: Bsae")),
        (
            " SET $1, 5 * Bsae # a comment",
            Fails("Undefined symbol: Bsae"),
        ),
        (" SET $1,5 - 3 apples", Is(set1!(2))),
        (" SET $1,5 +", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 +; SET $2,6", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 + 'ab'", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 + #xyz", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 + - 3", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 - \"see\"", Warns(set1!(5), IN_COMMENT)),
        (" BYTE 1 +", Warns(&[1], IN_COMMENT)),
        (" BYTE 1 + , 2", Warns(&[1], IN_COMMENT)),
        (" POP - 3", Warns(&[0xf8, 0, 0, 0], IN_COMMENT)),
        ("x GREG - 5\n SET $1,5", Warns(set1!(5), IN_COMMENT)),
        (" HALT - done", Is(&[0, 0, 0, 0])),
        (" SET $1,5 +\r", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5+ 3", Fails("syntax error")),
        (
            " SET $1,5 - see, later",
            Fails("must be separated from the statement by a blank"),
        ),
    ]);
}

#[test]
fn a_name_with_words_after_it_warns() {
    check(&[
        (
            " SET $1, 5 & Base are belong to us",
            Warns(set1!(4), IN_EXPRESSION),
        ),
        (
            " SET $1, 5 * b are belong to us",
            Warns(set1!(25), IN_EXPRESSION),
        ),
        (
            " SET $1, a - b then a comment",
            Warns(set1!(7), IN_EXPRESSION),
        ),
        (" SET $1, (a - b) then a comment", Is(set1!(7))),
        (
            " SET $1, 5 - -b are belong to us",
            Warns(set1!(10), "`- -b` is read as part of the expression"),
        ),
        (" SET $1, 5 & load five", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 - (see below)", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 - -(see below)", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 - $(see below)", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 & Base şöyle", Warns(set1!(4), IN_EXPRESSION)),
        (" SET $1,5 & load été", Warns(set1!(5), IN_COMMENT)),
        (" SET $1,5 + (3", Warns(set1!(5), IN_COMMENT)),
        (
            " SET $1,8 + 3 * (see below); SET $2,6",
            Warns(set1!(11), IN_COMMENT),
        ),
        (" TETRA 1 - (see below)", Warns(&[0, 0, 0, 1], IN_COMMENT)),
        (" SET $1,5 - (3) words", Is(set1!(2))),
        (" SET $1,5 - (see) words", Fails("Undefined symbol: see")),
        (" SET $1,5 // (see below)", Is(set1!(5))),
        (" SET $1,5+(3", Fails("syntax error")),
        (" SET $1,(3", Fails("unterminated group")),
        (" HALT - (see below)", Is(&[0, 0, 0, 0])),
        (" SET $1, 5 - load five", Warns(set1!(5), IN_COMMENT)),
        (
            " SET $1, 5 - load five; SET $2,6",
            Warns(set1!(5), IN_COMMENT),
        ),
        (" SET $1, 8 + 3 * load five", Warns(set1!(11), IN_COMMENT)),
        (" TETRA 1 & load five", Warns(&[0, 0, 0, 1], IN_COMMENT)),
        (
            " OCTA 1 + later words\nlater SWYM",
            Warns(&[0, 0, 0, 0, 0, 0, 1, 9, 0xfd, 0, 0, 0], IN_EXPRESSION),
        ),
        (
            "x IS 5 - later words\nlater SWYM",
            Fails("Undefined symbol: later"),
        ),
        ("x IS 5 - load five\n SET $1,x", Warns(set1!(5), IN_COMMENT)),
        (
            "x GREG 5 - later words\nlater SWYM",
            Fails("Undefined symbol: later"),
        ),
    ]);
}
