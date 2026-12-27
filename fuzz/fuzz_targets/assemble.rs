#![no_main]

use checksmix::MMixAssembler;
use checksmix::MmoDecoder;
use checksmix::Preprocessor;
use libfuzzer_sys::fuzz_target;

/// Nesting depth past which an input only probes the machine's stack.
const SKIP_DEPTH: usize = 256;

/// True when some line holds more than `SKIP_DEPTH` characters that can open
/// a nesting level: `(` and the prefix operators `+ - ~ $ &`. `)` is not
/// subtracted, since one inside a string or character constant closes
/// nothing. The count over-estimates, which only narrows what the fuzzer
/// explores.
fn nested_too_deep(text: &str) -> bool {
    text.split('\n').any(|line| {
        line.chars()
            .filter(|c| matches!(c, '(' | '+' | '-' | '~' | '$' | '&'))
            .count()
            > SKIP_DEPTH
    })
}

/// The object bytes and warnings, or the error.
type Outcome = Result<(Vec<u8>, Vec<String>), String>;

fn outcome(mut assembler: MMixAssembler) -> Outcome {
    assembler.parse()?;
    Ok((
        assembler.generate_object_code(),
        assembler.warnings().to_vec(),
    ))
}

/// Asserts that the preprocessed form of `text` assembles as `original` did.
/// Source that `write_to` refuses has no preprocessed form.
fn round_trip(text: &str, original: &Outcome) {
    let mut preprocessor = Preprocessor::new();
    preprocessor.add_source(text, "fuzz.mms");
    let mut printed = Vec::new();
    if preprocessor.write_to(&mut printed).is_err() {
        return;
    }
    let printed = String::from_utf8(printed).expect("UTF-8 source prints as UTF-8");
    let reread = outcome(MMixAssembler::new(&printed, "printed.mms"));
    assert_eq!(original, &reread, "preprocessed source: {printed:?}");
}

fn assemble(text: &str) {
    let original = outcome(MMixAssembler::new(text, "fuzz.mms"));
    round_trip(text, &original);
    let Ok((object, _)) = original else {
        return;
    };

    // Generator and decoder must agree: a decode error on code this
    // release's own generator just emitted is a finding.
    let decoder = MmoDecoder::new(object);
    if let Err(err) = decoder.decode(|_, _| {}) {
        panic!("generated object code failed to decode: {err}");
    }
}

// A file the CLI would reject before ever assembling it: non-UTF-8 input
// never reaches `MMixAssembler::new`.
fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if nested_too_deep(text) {
        return;
    }
    assemble(text);
});
