use simplex::{Code, Failure, Finding, Report};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::tempdir;

const PLAIN: &str = "pub fn main() -> i64 {\n    1\n}\n";
const NEST: &str = "pub fn value() -> i64 {\n    1\n}\n";
const MAIN: &str = "import nest\n\npub fn main() -> i64 {\n    nest.value()\n}\n";
const DOMAINS: [&str; 9] = [
    "async", "borrow", "comptime", "control", "dylib", "lexical", "meta", "model", "module",
];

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
    if source.starts_with("pub fn value") {
        return Err(Finding {
            code: Code::Comment,
            line: 6,
            column: 4,
        });
    }
    simplex::tokenize(source)
}

fn plant(root: &Path, domain: &str, file: &str, source: &str) {
    for name in DOMAINS {
        let dir = root.join(name);
        fs::create_dir_all(dir.join("pass")).expect("mkdir");
        fs::write(dir.join("suite.toml"), format!("domain = \"{name}\"\n")).expect("manifest");
    }
    fs::write(root.join(domain).join("pass").join(file), source).expect("write");
}

fn sentinel(result: Result<Report, Failure>, file: &str, at: (usize, usize)) {
    match result {
        Err(Failure::Unexpected {
            file: name,
            finding,
            ..
        }) => {
            assert_eq!(name, file);
            assert_eq!(
                (finding.code, finding.line, finding.column),
                (Code::Comment, at.0, at.1)
            );
        }
        other => panic!("unexpected suite result: {other:?}"),
    }
}

#[test]
fn reformatted() {
    let scratch = tempdir().expect("tempdir");
    plant(scratch.path(), "control", "plain.sx", PLAIN);
    sentinel(
        simplex::suite::examine(reform, scratch.path()),
        "plain.sx",
        (8, 3),
    );
}

#[test]
fn recursive() {
    let scratch = tempdir().expect("tempdir");
    plant(scratch.path(), "module", "main.sx", MAIN);
    fs::write(scratch.path().join("module/pass/nest.sx"), NEST).expect("write nest");
    sentinel(
        simplex::suite::examine(reject, scratch.path()),
        "main.sx",
        (6, 4),
    );
}
