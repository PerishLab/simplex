use simplex::{Code, Finding};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::tempdir;

const PLAIN: &str = "pub main := () -> i64 {\n    1\n}\n";
const NEST: &str = "pub value := () -> i64 {\n    1\n}\n";
const MAIN: &str = "import nest\n\npub main := () -> i64 {\n    nest.value()\n}\n";

fn reform(source: &str) -> Result<Vec<simplex::Token>, Finding> {
    static STAGE: AtomicUsize = AtomicUsize::new(0);
    if STAGE.fetch_add(1, Ordering::SeqCst) == 0 {
        return simplex::tokenize(source);
    }
    Err(Finding {
        code: Code::Comment,
        line: 8,
        column: 3,
    })
}

fn reject(source: &str) -> Result<Vec<simplex::Token>, Finding> {
    if source.starts_with("pub value :=") {
        return Err(Finding {
            code: Code::Comment,
            line: 6,
            column: 4,
        });
    }
    simplex::tokenize(source)
}

fn sentinel(found: Finding, at: (usize, usize)) {
    assert_eq!(
        (found.code, found.line, found.column),
        (Code::Comment, at.0, at.1)
    );
}

#[test]
fn reformatted() {
    let found = simplex::read(reform, None, None, PLAIN).unwrap_err();
    sentinel(found, (8, 3));
}

#[test]
fn recursive() {
    let scratch = tempdir().expect("tempdir");
    fs::write(scratch.path().join("nest.sx"), NEST).expect("write nest");
    let found = simplex::read(reject, Some("main.sx"), Some(scratch.path()), MAIN).unwrap_err();
    sentinel(found, (6, 4));
}
