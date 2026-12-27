//! Every `.mms` file under `examples/`, `tests/fixtures/` and `tests/golden/`
//! assembles the same from its preprocessed form as from the original.

use checksmix::{MMixAssembler, Preprocessor, read_source};
use std::fs;
use std::path::{Path, PathBuf};

fn mms_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            mms_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "mms") {
            found.push(path);
        }
    }
}

/// `source`, read as `name`, expanded from the directory `name` is in.
fn preprocess(source: String, name: &Path) -> Option<Preprocessor> {
    let mut preprocessor = Preprocessor::new();
    let base = name.parent().unwrap();
    preprocessor
        .add_source_with_includes(source, name.to_str().unwrap(), base, &read_source)
        .ok()?
        .then_some(preprocessor)
}

/// The error, or the object bytes and warnings.
fn assemble(source: Preprocessor) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut assembler = MMixAssembler::from_preprocessor(source);
    assembler.parse()?;
    Ok((
        assembler.generate_object_code(),
        assembler.warnings().to_vec(),
    ))
}

#[test]
fn preprocessed_files_assemble_as_the_originals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for directory in ["examples", "tests/fixtures", "tests/golden"] {
        mms_files(&root.join(directory), &mut files);
    }

    let mut compared = 0;
    for path in &files {
        let Some(original) = read_source(path)
            .ok()
            .and_then(|source| preprocess(source, path))
        else {
            continue;
        };
        let mut printed = Vec::new();
        original.write_to(&mut printed).unwrap();
        let printed = String::from_utf8(printed).unwrap();
        let reread = preprocess(printed, path).expect("preprocessed source holds text");

        assert_eq!(assemble(original), assemble(reread), "{}", path.display());
        compared += 1;
    }

    assert!(
        compared >= 30,
        "only {compared} of {} compared",
        files.len()
    );
}
