//! Tests for lexical conformance, comment/remark diagnostics and located error messages.

use super::*;

// ---- Lexical conformance (C9.2) ------------------------------------

/// Either diagnostic a dangling operator's abutting text may raise -- an
/// unterminated group or a missing blank -- rather than a specific one.
fn assert_abutting_text_is_rejected(source: &str) {
    let mut asm = MMixAssembler::new(source, "<test>");
    let err = asm
        .parse()
        .err()
        .unwrap_or_else(|| panic!("expected an error for {source:?}, parse succeeded"));
    assert!(
        err.contains("separated from the statement by a blank")
            || err.contains("unterminated group"),
        "error for {source:?} does not name the remark rule: {err}"
    );
}

#[test]
fn test_semicolon_separates_two_statements_on_one_line() {
    let mut asm = MMixAssembler::new("SETL $1,1; ADD $1,$1,1", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 2);
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 1));
    assert_eq!(asm.instructions[1].1, MMixInstruction::ADDI(1, 1, 1));
}

#[test]
fn test_semicolon_needs_no_surrounding_blank() {
    let mut asm = MMixAssembler::new("SETL $1,1;ADD $1,$1,1", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 2);
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 1));
    assert_eq!(asm.instructions[1].1, MMixInstruction::ADDI(1, 1, 1));
}

#[test]
fn test_label_after_semicolon_is_defined_at_that_statements_address() {
    let mut asm = MMixAssembler::new("SETL $1,1;Here ADD $1,$1,1", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.labels.get("Here"), Some(&4));
}

#[test]
fn test_three_statements_on_one_line() {
    let mut asm = MMixAssembler::new("SETL $1,1;SETL $2,2;SETL $3,3", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 3);
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 1));
    assert_eq!(asm.instructions[1].1, MMixInstruction::SETL(2, 2));
    assert_eq!(asm.instructions[2].1, MMixInstruction::SETL(3, 3));
}

#[test]
fn test_empty_statements_between_and_around_semicolons_parse() {
    for source in [";;", "SETL $1,1;"] {
        let mut asm = MMixAssembler::new(source, "<test>");
        asm.parse()
            .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
    }
}

#[test]
fn test_percent_comment_wins_over_a_later_semicolon() {
    let mut asm = MMixAssembler::new("SETL $1,1 % note; ADD $1,$1,1", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 1);
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 1));
}

#[test]
fn test_semicolon_inside_a_string_literal_is_ordinary_text() {
    let mut asm = MMixAssembler::new("BYTE \";\"", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 1);
    assert_eq!(asm.instructions[0].1, MMixInstruction::BYTE(0x3B));
}

#[test]
fn test_semicolon_inside_a_char_literal_is_ordinary_text() {
    assert_first_instruction("SET $1,';'", MMixInstruction::SETL(1, 0x3B));
}

#[test]
fn test_whole_line_comment_openers_contribute_nothing() {
    for opener in [";", "*", "#", "/", "-"] {
        let source = format!("{opener} not a statement\nSETL $1,1");
        let mut asm = MMixAssembler::new(&source, "<test>");
        asm.parse()
            .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
        assert_eq!(asm.instructions.len(), 1, "for opener {opener:?}");
        assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 1));
    }
}

#[test]
fn test_column_one_colon_and_underscore_still_open_a_label() {
    let mut asm = MMixAssembler::new(":Foo HALT\n_Bar HALT", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    // `:Foo` opts out of (the empty) active prefix and is keyed at the
    // root without its colon.
    assert_eq!(asm.labels.get("Foo"), Some(&0));
    assert_eq!(asm.labels.get("_Bar"), Some(&4));
}

#[test]
fn test_line_starting_with_a_digit_still_parses() {
    assert_first_instruction("16ADDU $1,$2,$3", MMixInstruction::ADDU16(1, 2, 3));
}

#[test]
fn test_indented_percent_comment_still_a_comment() {
    let mut asm = MMixAssembler::new("SETL $1,1\n    % note\nSETL $2,2", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 2);
}

#[test]
fn test_leading_zero_literal_is_decimal_not_octal() {
    assert_first_instruction("SETL $1,0100", MMixInstruction::SETL(1, 100));
}

/// SETI assembles a leading-zero literal by its decimal value, never octal:
/// `-010` and `-10` assemble the same. SET's out-of-range error quotes the
/// operand's own source text, leading zero included, not its value.
#[test]
fn test_negative_leading_zero_literal_assembles_as_decimal_not_octal() {
    // SETI takes any value, so this pins the leading zero reading decimal
    // (-10) rather than octal (-8); the SET error below quotes the operand
    // text verbatim, so it does not show that reading on its own.
    assert_first_instruction("SETI $1,-010", MMixInstruction::SET(1, u64::MAX - 9));
    assert_first_instruction("SETI $1,-10", MMixInstruction::SET(1, u64::MAX - 9));
    assert_eq!(
        assemble_err("SET $1,-010"),
        "<test>:1:8: immediate operand -010 out of range 0..65535 for SET; use SETI or NEG for a negative constant"
    );
}

#[test]
fn test_hex_literal_forms_unaffected_by_octal_removal() {
    assert_first_instruction("SET $1,0x10", MMixInstruction::SETL(1, 16));
    assert_first_instruction("SET $1,#10", MMixInstruction::SETL(1, 16));
}

#[test]
fn test_leading_zero_literal_with_a_single_trailing_digit() {
    assert_first_instruction("SETL $1,08", MMixInstruction::SETL(1, 8));
}

#[test]
fn test_remark_after_an_operand_is_ignored() {
    assert_first_instruction(
        "ADD $1,$2,$3 sum of the parts",
        MMixInstruction::ADD(1, 2, 3),
    );
    assert_first_instruction("SET $1,5 the answer", MMixInstruction::SETL(1, 5));
    assert_first_instruction("SET $1,(2 + 3) ) stray", MMixInstruction::SETL(1, 5));
}

#[test]
fn test_remark_after_an_empty_operand_list_is_ignored() {
    assert_first_instruction("HALT exit here", MMixInstruction::HALT);
}

#[test]
fn test_abutting_text_is_rejected() {
    for source in ["SETL $1,2abc", "SET $1,5)", "SET $1,3/", "SET $1,4//"] {
        assert_abutting_text_is_rejected(source);
    }
}

#[test]
fn test_division_inside_an_expression_or_group_is_untouched() {
    assert_first_instruction("SET $1,3/4", MMixInstruction::SETL(1, 0));
    assert_first_instruction("SET $1,(3 / 4)", MMixInstruction::SETL(1, 0));
    assert_first_instruction("SET $1,8/4", MMixInstruction::SETL(1, 2));
}

#[test]
fn test_whitespace_around_commas_in_operand_lists_still_parses() {
    assert_first_instruction_matches("TRAP 0, Time, 2", |inst| {
        matches!(inst, MMixInstruction::TRAP(0, _, 2))
    });
    assert_first_instruction("SETI $2, 10", MMixInstruction::SET(2, 10));
}

#[test]
fn test_unrecognized_opcode_after_a_label_is_rejected() {
    // `ADDx` fails `word_end`, so it never matches ADD; nothing follows
    // it but `a,b,1` (register aliases via IS), so `ADDx` reads as a
    // bare label. A label statement holds nothing but blanks and a
    // comment, so this is a syntax error -- but `ADDx` is a perfectly
    // valid label, and `a` alone is just as plausible a culprit as
    // `ADDx`, so the diagnostic prints the whole statement and leaves
    // the reader to place the fault, rather than guess a single word.
    let source = "a IS $1\nb IS $2\nADDx a,b,1";
    assert!(assemble_err(source).contains("unknown operation: ADDx a,b,1"));
}

#[test]
fn test_known_directive_missing_its_operand_is_not_unknown_operation() {
    // `IS`, `LOC` and `SET` are all real keywords; each is just
    // missing what must follow it. The branch that rejects a truly
    // unrecognized opcode must not fire here -- these are malformed,
    // not unknown -- so pest's own "expected ..." diagnostic surfaces
    // instead, the same shape base reports. `GREG`'s operand is
    // optional (an empty field holds 0), so `Foo GREG` assembles and
    // does not belong in this list.
    for source in ["Foo IS", "Foo LOC", "Foo SET"] {
        let err = assemble_err(source);
        assert!(
            !err.contains("unknown operation"),
            "{source:?} must not be misreported as an unknown operation: {err}"
        );
    }
}

#[test]
fn test_a_debug_line_is_an_unknown_operation() {
    let err = assemble_err("\tLOC\t#100\nMain\tdebug \"hi\"\n");
    assert!(
        err.starts_with("<test>:2:") && err.contains("syntax error: unknown operation"),
        "{err}"
    );
}

#[test]
fn test_debug_is_not_a_predefined_symbol() {
    let err = assemble_err("\tLOC\t#100\nMain\tTRAP\t0,Debug,0\n");
    assert!(err.contains("Undefined symbol: Debug"), "{err}");

    let mut asm = MMixAssembler::new("Debug\tIS\t7\n\tTRAP\t0,Halt,Debug\n", "<test>");
    asm.parse().expect("a program may define its own Debug");
}

#[test]
fn test_unclosed_group_check_ignores_parens_in_other_statements() {
    // "ADDx a,b" is unrecognized on its own -- independent of the
    // second statement's unclosed group in "(4+5" -- so the first
    // statement's own diagnostic must print its own text alone, not
    // borrow "unterminated group" from a sibling's parens that
    // whole-line scanning would have seen and this statement's own
    // (paren-free) text does not have.
    let err = assemble_err("ADDx a,b;SET $2,(4+5");
    assert!(
        err.contains("unknown operation: ADDx a,b"),
        "expected the first statement's own diagnostic, got: {err}"
    );
    assert!(
        !err.contains("unterminated group"),
        "must not borrow the second statement's unclosed group, got: {err}"
    );
}

#[test]
fn test_unknown_operation_statement_keeps_a_percent_inside_a_literal() {
    // A `%` inside a string or character literal is ordinary text,
    // not this release's comment opener -- the same rule `BYTE ";"`
    // relies on for `;`. Cutting the printed statement at the first
    // `%` anywhere, ignoring literal contents, truncates it mid-quote
    // and shows the reader an unterminated string they never wrote.
    let err = assemble_err(r#"ADDx "50%",b"#);
    assert!(
        err.contains(r#"unknown operation: ADDx "50%",b"#),
        "expected the literal's `%` to survive intact, got: {err}"
    );
    let err = assemble_err("ADDx '%',b");
    assert!(
        err.contains("unknown operation: ADDx '%',b"),
        "expected the literal's `%` to survive intact, got: {err}"
    );
    // A character literal's scan must consume exactly one character
    // plus its closing quote: it must not over-consume into whatever
    // follows just because that character happens to be a backslash.
    let err = assemble_err("ADDx '\\'\"50%\"");
    assert!(
        err.contains("unknown operation: ADDx '\\'\"50%\""),
        "expected both literals to survive intact, got: {err}"
    );
    let err = assemble_err("ADDx '\\''%'");
    assert!(
        err.contains("unknown operation: ADDx '\\''%'"),
        "expected both literals to survive intact, got: {err}"
    );
}

#[test]
fn test_unclosed_group_check_reaches_a_statement_after_a_valid_one() {
    // The first statement is fully valid ("Main HALT"); the second, past
    // the `;`, opens a group it never closes and is reported as such, at
    // its own column.
    let err = assemble_err("Main HALT      ;SET $2,(4+5");
    assert!(
        err.contains("<test>:1:21:") && err.contains("unterminated group"),
        "expected an unterminated-group diagnostic at column 21, got: {err}"
    );
}

#[test]
fn test_unclosed_paren_in_ignored_commentary_is_not_an_unterminated_group() {
    // The guard that catches a real unclosed group only applies to a
    // label that never resolved to an instruction or directive.
    // "HALT" fully matches on its own, so "note (see below" is
    // ordinary ignored commentary -- a stray `(` there is not a
    // group, and must not be reported as one.
    let mut asm = MMixAssembler::new("Main HALT note (see below", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions[0].1, MMixInstruction::HALT);
}

#[test]
fn test_unclosed_group_check_ignores_parens_in_a_string_literal() {
    // A `(` quoted inside a string is data, not a group opener; the
    // unclosed-group check must not count it.
    let mut asm = MMixAssembler::new("Main SET $1,5;BYTE \"(\"", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 5));
    assert_eq!(asm.instructions[1].1, MMixInstruction::BYTE(b'('));
}

#[test]
fn test_unclosed_group_check_ignores_parens_in_a_string_literal_reduced() {
    let mut asm = MMixAssembler::new("Main BYTE \"(\" stray", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions[0].1, MMixInstruction::BYTE(b'('));
}

// ---- Comment and remark map (C9.2) ----------------------------------
//
// Three mechanisms produce this map: the preprocessor drops a line whose
// first nonblank character is no letter, digit, `:` or `_`; the grammar's `;`
// separator decides where one statement ends and the next begins; and the
// remark check reads what follows the last statement as a comment unless it
// abuts the statement or stands where a statement starts.
// `tests/line_rules.rs` is the specification. A cell below is named for the
// mechanism that decides it.

// -- Column 1: every marker discards the line -------------------------
//
// Each payload abuts its operand (`2abc`), which is a syntax error if
// parsed at all, so a passing assertion proves the line was discarded,
// never merely tolerated.

#[test]
fn test_percent_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("%SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_hash_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("#SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_bang_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("!SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_dot_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new(".SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_at_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("@SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_semicolon_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new(";SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_asterisk_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("*SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_slash_in_column_one_discards_the_line() {
    let mut asm = MMixAssembler::new("/SETL $1,2abc", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert!(asm.instructions.is_empty());
}

#[test]
fn test_a_letter_colon_or_underscore_in_column_one_still_opens_a_label() {
    let mut asm = MMixAssembler::new("Main HALT\n:Foo HALT\n_Bar HALT", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.labels.get("Main"), Some(&0));
    // `:Foo` names the same root symbol as `Foo`, keyed without the
    // colon.
    assert_eq!(asm.labels.get("Foo"), Some(&4));
    assert_eq!(asm.labels.get("_Bar"), Some(&8));
}

// -- Indented alone: a marker line between two real instructions -----
//
// The preprocessor drops a marker line however far it is indented, its `;`
// tail included. A line that opens with a word is no marker line, so its
// text reaches the assembler.

#[test]
fn test_percent_indented_alone_is_a_comment_the_tailed_statement_is_lost() {
    let mut asm = MMixAssembler::new("SETL $1,1\n    % note; SETL $2,2", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 1);
}

#[test]
fn test_marker_indented_alone_is_a_comment_the_tailed_statement_is_lost() {
    for marker in ["#", "!", ".", "@"] {
        let source = format!("SETL $1,1\n    {marker} note; SETL $2,2");
        let mut asm = MMixAssembler::new(&source, "<test>");
        asm.parse()
            .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
        assert_eq!(asm.instructions.len(), 1, "for marker {marker:?}");
    }
}

#[test]
fn test_no_marker_indented_alone_is_an_unknown_operation() {
    // No marker at all: the indented prose's first word reads as a
    // label, and the second word is text a label statement cannot
    // carry, so together they are an unknown operation.
    assert!(
        assemble_err("SETL $1,1\n    note text\nSETL $3,3")
            .contains("unknown operation: note text",)
    );
}

// -- Trailing: the same run after a complete statement ---------------
//
// The trailing `;` cell (four outcomes) is pinned separately below; it
// is not one of these.

#[test]
fn test_percent_wins_over_a_later_semicolon_dropping_the_second_statement() {
    // `%` beats a later `;` because it is a pest implicit comment,
    // consumed before the `;`-loop ever runs.
    let mut asm = MMixAssembler::new("SETL $1,1 % note; SETL $2,2", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions.len(), 1);
}

#[test]
fn test_marker_trailing_is_a_comment_the_tailed_statement_is_lost() {
    for marker in ["#", "!", ".", "@"] {
        let source = format!("SETL $1,1 {marker} note; SETL $2,2");
        let mut asm = MMixAssembler::new(&source, "<test>");
        asm.parse()
            .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
        assert_eq!(asm.instructions.len(), 1, "for marker {marker:?}");
    }
}

// -- Text that abuts a statement, and text that follows a blank --------

#[test]
fn test_abutting_remark_must_be_separated_by_a_blank() {
    assert!(assemble_err("SETL $1,2abc").contains("separated from the statement by a blank"));
}

#[test]
fn test_a_spaced_operator_computes_and_any_other_character_opens_a_comment() {
    for (c, value) in [
        ("+", 9),
        ("-", 3),
        ("*", 18),
        ("/", 2),
        ("&", 2),
        ("|", 7),
        ("^", 5),
        ("<<", 48),
        (">>", 0),
        (",", 6),
        ("~", 6),
        ("<", 6),
        (">", 6),
        ("$", 6),
    ] {
        assert_first_instruction(&format!("SETL $1,6 {c} 3"), MMixInstruction::SETL(1, value));
    }
}

#[test]
fn test_remark_opening_with_a_letter_is_ignored() {
    assert_first_instruction(
        "ADD $1,$2,$3 sum of the parts",
        MMixInstruction::ADD(1, 2, 3),
    );
}

#[test]
fn test_remark_opening_with_underscore_or_colon_is_ignored_too() {
    assert_first_instruction("ADD $1,$2,$3 _underscore", MMixInstruction::ADD(1, 2, 3));
    assert_first_instruction("ADD $1,$2,$3 :colon", MMixInstruction::ADD(1, 2, 3));
}

// -- The trailing `;`: four outcomes -----------------------------------

#[test]
fn test_trailing_semicolon_lone_word_defines_a_label() {
    // a lone word after ';' is defined as a label
    let mut asm = MMixAssembler::new("SET $1,0 ; counter\nSET $2,counter", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.labels.get("counter"), Some(&4));
    assert_eq!(asm.instructions[1].1, MMixInstruction::SETL(2, 4));

    // Control: behind a real comment, `counter` is never defined.
    assert!(
        assemble_err("SET $1,0 % counter\nSET $2,counter").contains("Undefined symbol: counter",)
    );
}

#[test]
fn test_trailing_semicolon_lone_word_defines_an_is_constant() {
    // IS matches in upper case only; lower-case `is` is not the
    // directive.
    let mut asm = MMixAssembler::new("SET $1,0 ; offset IS 8\nSET $2,offset", "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions[1].1, MMixInstruction::SETL(2, 8));

    // Control: behind a real comment, `offset` is never defined.
    assert!(
        assemble_err("SET $1,0 % offset IS 8\nSET $2,offset").contains("Undefined symbol: offset",)
    );
}

#[test]
fn test_trailing_semicolon_prose_that_reads_as_a_bad_expression_is_an_error() {
    // IS matches in upper case only.
    assert!(assemble_err("SET $1,0 ; this IS invalid").contains("Undefined symbol: invalid"));
}

#[test]
fn test_trailing_semicolon_prose_that_reads_as_an_unknown_operation_is_an_error() {
    assert!(
        assemble_err("SET $1,0 ; set the counter").contains("unknown operation: set the counter",)
    );
}

// -- `#` after a statement -------------------------------------------

#[test]
fn test_hash_shield_ignores_arbitrary_trailing_prose() {
    assert_first_instruction(
        "SET $1,0 # anything at all here",
        MMixInstruction::SETL(1, 0),
    );
}

#[test]
fn test_bare_trailing_hash_assembles_like_no_remark_at_all() {
    assert_first_instruction("SET $1,0 #", MMixInstruction::SETL(1, 0));
}

// -- The three remaining pins -----------------------------------------

#[test]
fn test_percent_inside_a_literal_is_ordinary_text_not_a_comment() {
    let mut asm = MMixAssembler::new(r#"BYTE "50%""#, "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(
        asm.instructions
            .iter()
            .map(|(_, i)| i.clone())
            .collect::<Vec<_>>(),
        vec![
            MMixInstruction::BYTE(b'5'),
            MMixInstruction::BYTE(b'0'),
            MMixInstruction::BYTE(b'%'),
        ]
    );

    // The same literal survives intact in the unknown-operation
    // diagnostic rather than truncating at the `%`.
    assert!(assemble_err(r#"ADDx "50%",b"#).contains(r#"unknown operation: ADDx "50%",b"#));
}

#[test]
fn test_at_is_a_valid_operand_but_bang_and_dot_have_no_grammar_token() {
    assert_first_instruction("SET $1,@", MMixInstruction::SETL(1, 0));
    assert!(assemble_err("SET $1,!").contains("unknown operation: SET $1,!"));
    assert!(assemble_err("SET $1,.").contains("unknown operation: SET $1,."));
}

// ---- Remark diagnostics: full message, every position row ----

#[test]
fn test_abutting_text_messages_pin_position_and_text() {
    assert_eq!(
        assemble_err("SETL $1,2abc"),
        "<test>:1:10: syntax error: a remark must be separated from the statement by a blank"
    );
    assert_eq!(
        assemble_err("HALT+3"),
        "<test>:1:5: syntax error: a remark must be separated from the statement by a blank"
    );
}

#[test]
fn test_comment_warnings_pin_position_and_text() {
    let mut asm = MMixAssembler::new(
        "Base IS 100\nMain SET $1,5 & Base are belong to us\n SET $1,5 & load five\n \
         SET $1,5 - -(see below)\n BYTE 1 + , 2\n \
         SET $1,5 - $(see below)",
        "<test>",
    );
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(
        asm.warnings(),
        [
            "<test>:2:15: warning: `& Base` is read as part of the expression, not a comment",
            "<test>:3:11: warning: `& load` is read as a comment: `load` is not defined",
            "<test>:4:11: warning: `- -(` is read as a comment: the group is not an expression",
            "<test>:5:9: warning: `+` is read as a comment: no operand follows it",
            "<test>:6:11: warning: `- $(` is read as a comment: the group is not an expression",
        ]
    );
}

fn no_operand_warning(column: usize, operator: &str) -> String {
    format!("<test>:1:{column}: warning: `{operator}` is read as a comment: no operand follows it")
}

fn warnings_of(source: &str) -> Vec<String> {
    let mut asm = MMixAssembler::new(source, "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
    asm.warnings().to_vec()
}

#[test]
fn test_every_binary_operator_warns_when_no_operand_follows_it() {
    for operator in ["+", "-", "|", "^", "*", "/", "<<", ">>", "&"] {
        assert_eq!(
            warnings_of(&format!("\tSET $1,5 {operator}")),
            [no_operand_warning(11, operator)]
        );
    }
    for mark in ["%", "//", "~", "$", ",", "<", ">", "="] {
        let source = format!("\tSET $1,5 {mark}");
        assert_eq!(warnings_of(&source), Vec::<String>::new(), "{source:?}");
    }
}

#[test]
fn test_an_operation_that_may_omit_its_operand_warns_of_a_spaced_operator() {
    for operation in ["TRAP", "TRIP", "POP", "RESUME", "SWYM", "SYNC", "x GREG"] {
        for tail in ["- note", "- (see below)"] {
            assert_eq!(
                warnings_of(&format!("{operation} {tail}")),
                [no_operand_warning(operation.len() + 2, "-")],
                "{operation} {tail}"
            );
        }
    }
}

#[test]
fn test_a_spaced_operator_is_quiet_where_no_operand_could_stand() {
    for source in [
        "\tHALT - done",
        "\tPREFIX p - old",
        "\tBSPEC 1\n\tESPEC - done",
        "Loop - top",
        "Loop +",
        "2H + 3",
    ] {
        assert_eq!(warnings_of(source), Vec::<String>::new(), "{source:?}");
    }
}

#[test]
fn test_a_name_is_defined_under_the_active_prefix() {
    let mut asm = MMixAssembler::new(
        "PREFIX p:\nx IS 3\n SET $1,5 + x words\nPREFIX :\n SET $1,5 + x words",
        "<test>",
    );
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse: {e}"));
    assert_eq!(asm.instructions[0].1, MMixInstruction::SETL(1, 8));
    assert_eq!(asm.instructions[1].1, MMixInstruction::SETL(1, 5));
    assert_eq!(asm.warnings().len(), 2);
}

#[test]
fn test_a_directive_taking_its_value_early_refuses_a_later_name() {
    for (directive, operand) in [("LOC", "#100"), ("LOCAL", "$40"), ("BSPEC", "1")] {
        let source = format!("\t{directive} {operand} - later words\nlater IS 1");
        let column = directive.len() + operand.len() + 6;
        assert_eq!(
            assemble_err(&source),
            format!("<test>:1:{column}: Undefined symbol: later")
        );
    }
}

#[test]
fn test_unknown_operation_with_no_statement_ahead_pins_position_and_text() {
    assert_eq!(
        assemble_err("9Bar\tSETL\t$1,1"),
        "<test>:1:1: syntax error: unknown operation: 9Bar\tSETL\t$1,1"
    );
    assert_eq!(
        assemble_err("SETL $1,1;9foo"),
        "<test>:1:11: syntax error: unknown operation: 9foo"
    );
    assert_eq!(
        assemble_err("  2 apples"),
        "<test>:1:3: syntax error: unknown operation: 2 apples"
    );
}

// ---- Locations: file:line:col on every assembler error ----------------

#[test]
fn test_symbol_redefined_names_file_line_and_column() {
    assert_eq!(
        assemble_err("X IS 1\nMain HALT;X IS 2\n"),
        "<test>:2:11: symbol 'X' redefined (first defined at <test>:1)"
    );
}

#[test]
fn test_predefined_symbol_redefined_after_use_names_file_line_and_column() {
    assert_eq!(
        assemble_err("Main SET $1,Fputs\nSetup HALT;Fputs IS 9\n"),
        "<test>:2:12: predefined symbol 'Fputs' redefined after its \
             value was used at <test>:1"
    );
}

#[test]
fn test_bspec_unterminated_names_the_bspec_keywords_column() {
    assert_eq!(
        assemble_err("Main HALT\n\tBSPEC 1\nBYTE 1\n"),
        "<test>:2:2: syntax error: BSPEC has no matching ESPEC before end of input"
    );
}

#[test]
fn test_local_over_threshold_names_the_operands_column() {
    assert_eq!(
        assemble_err("G1 GREG 0\nLOCAL $254\nMain HALT\n"),
        "<test>:2:7: LOCAL $254 is not below the global threshold $254"
    );
}

#[test]
fn test_bspec_content_error_names_the_offending_opcodes_column() {
    assert_eq!(
        assemble_err("BSPEC 1\nMain HALT\nESPEC\n"),
        "<test>:2:6: syntax error: an instruction is not allowed inside BSPEC/ESPEC"
    );
}

#[test]
fn test_takes_no_label_names_the_labels_column() {
    assert_eq!(
        assemble_err("Main HALT;Foo ESPEC\n"),
        "<test>:1:11: syntax error: ESPEC takes no label"
    );
}

#[test]
fn test_bspec_does_not_nest_names_the_inner_keywords_column() {
    assert_eq!(
        assemble_err("BSPEC 1\n\tBSPEC 2\nESPEC\nESPEC\nMain HALT\n"),
        "<test>:2:2: syntax error: BSPEC does not nest"
    );
}

#[test]
fn test_bspec_operand_too_wide_names_the_operands_column() {
    assert_eq!(
        assemble_err("BSPEC #10000\nMain HALT\nESPEC\n"),
        "<test>:1:7: syntax error: BSPEC operand 65536 does not fit in two bytes"
    );
}

#[test]
fn test_espec_unmatched_names_the_espec_keywords_column() {
    assert_eq!(
        assemble_err("Main HALT\n\tESPEC\n"),
        "<test>:2:2: syntax error: ESPEC has no matching BSPEC"
    );
}

#[test]
fn test_include_cycle_names_the_including_files_own_include_line() {
    let reader = fixture_reader(vec![
        ("a.mms", "INCLUDE b.mms\n"),
        ("b.mms", "  INCLUDE a.mms\n"),
    ]);
    let err = Preprocessor::new()
        .add_source_with_includes(
            "INCLUDE a.mms\n",
            "driver.mms",
            std::path::Path::new(""),
            &reader,
        )
        .unwrap_err();
    assert_eq!(
        err,
        "b.mms:1:3: include cycle detected: a.mms -> b.mms -> a.mms"
    );
}

#[test]
fn test_include_unreadable_file_names_the_including_files_own_include_line() {
    let reader = fixture_reader(vec![]);
    let err = Preprocessor::new()
        .add_source_with_includes(
            "\n\tINCLUDE missing.mms\n",
            "root.mms",
            std::path::Path::new(""),
            &reader,
        )
        .unwrap_err();
    assert_eq!(
        err,
        "root.mms:2:2: cannot read included file 'missing.mms': no such fixture file"
    );
}

#[test]
fn test_locate_fallback_prefixes_an_unlocated_error_and_passes_a_located_one_through() {
    let asm = MMixAssembler::new("", "<test>");
    assert_eq!(
        asm.locate_fallback("Empty instruction".to_string(), 3, 5),
        "<test>:3:5: Empty instruction"
    );
    let located = "<test>:1:1: symbol 'X' redefined (first defined at <test>:1)".to_string();
    assert_eq!(asm.locate_fallback(located.clone(), 3, 5), located);
}

const fn require_send_and_sync<T: Send + Sync>() {}
const _: () = require_send_and_sync::<MMixAssembler>();

fn assert_overflow_warnings(source: &str, sites: &[&str]) {
    let mut asm = MMixAssembler::new(source, "<test>");
    asm.parse()
        .unwrap_or_else(|e| panic!("failed to parse {source:?}: {e}"));
    let found: Vec<&str> = asm
        .warnings()
        .iter()
        .map(|w| w.split_once(": warning: ").map_or(w.as_str(), |(at, _)| at))
        .collect();
    assert_eq!(found, sites, "warning sites for {source:?}");
}

#[test]
fn test_each_statement_of_a_line_reports_its_own_column() {
    assert_overflow_warnings(" BYTE 256;BYTE 256", &["<test>:1:7", "<test>:1:16"]);
}

#[test]
fn test_a_column_counts_characters_rather_than_bytes() {
    assert_overflow_warnings(
        " BYTE \"é\";BYTE 256;BYTE 256",
        &["<test>:1:16", "<test>:1:25"],
    );
}

#[test]
fn test_a_line_directive_column_offsets_the_next_line_alone() {
    assert_overflow_warnings(
        "# 13:5 \"foo.mms\"\n BYTE 256;BYTE 256\n BYTE 256;BYTE 256",
        &[
            "foo.mms:13:11",
            "foo.mms:13:20",
            "foo.mms:14:7",
            "foo.mms:14:16",
        ],
    );
}

#[test]
fn test_a_later_statement_of_an_indented_line_locates_its_operand() {
    assert_eq!(
        assemble_err("    SET $1,1; SET $2,Undefined"),
        "<test>:1:22: Undefined symbol: Undefined"
    );
}
