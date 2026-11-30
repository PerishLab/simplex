use simplex::Code;
use simplex_hir::{Compiler, Fault, Graph, Linked};
use simplex_package::Coordinate;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

const NEST: &str = "pub value := () -> i64 {\n    1\n}\n";
const MAIN: &str = "import nest\n\npub main := () -> i64 {\n    nest.value()\n}\n";
const ROOT: &str = "import core.util\n\npub main := () -> i64 {\n    util.value()\n}\n";

fn mark(source: &str) -> Result<Vec<simplex::Token>, simplex::Finding> {
    if source.starts_with("pub value :=") {
        return Err(simplex::Finding {
            code: Code::Comment,
            line: 6,
            column: 4,
        });
    }
    simplex::tokenize(source)
}

fn expect(result: Result<impl Sized, Fault>) {
    match result {
        Err(Fault::Frontend(found)) => {
            assert_eq!(
                (found.code, found.line, found.column),
                (Code::Comment, 6, 4)
            );
        }
        Err(other) => panic!("unexpected diagnostic: {other}"),
        Ok(_) => panic!("scanner accepted the marked source"),
    }
}

fn plant(dir: &Path, name: &str, source: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir");
    }
    fs::write(path, source).expect("write");
}

fn linked(spec: &str, root: &Path) -> Linked {
    Linked {
        coordinate: Coordinate::parse(spec).expect("coordinate"),
        root: root.to_path_buf(),
        dependencies: BTreeMap::new(),
    }
}

#[test]
fn standalone() {
    let scratch = tempdir().expect("tempdir");
    let dir = scratch.path();
    plant(dir, "nest.sx", NEST);
    plant(dir, "main.sx", MAIN);
    expect(Compiler::new(mark).translate("app", &dir.join("main.sx"), false));
}

#[test]
fn lemma() {
    let scratch = tempdir().expect("tempdir");
    let core = scratch.path().join("core");
    let app = scratch.path().join("app");
    plant(&core, "util.sx", NEST);
    plant(&app, "main.sx", ROOT);
    let mut root = linked("perish/app/0.1.0/stable", &app);
    let dep = linked("perish/core/1.0.0/stable", &core);
    root.dependencies
        .insert("core".to_owned(), dep.coordinate.clone());
    let mut packages = BTreeMap::new();
    packages.insert(dep.coordinate.clone(), dep);
    expect(Compiler::new(mark).build(&Graph { root, packages }, false));
}
