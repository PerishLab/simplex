#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use super::scanner;
use serde::Deserialize;
use simplex::{Code, tokenize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    reject: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    file: String,
    code: Code,
}

fn paths(directory: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
}

pub(super) fn suite() -> BTreeMap<PathBuf, Option<Code>> {
    let mut cases = BTreeMap::new();
    for directory in paths(Path::new("../../cases")) {
        catalog(&directory, &mut cases);
    }
    cases
}

fn catalog(directory: &Path, cases: &mut BTreeMap<PathBuf, Option<Code>>) {
    let raw = fs::read_to_string(directory.join("suite.toml")).unwrap();
    let manifest: Manifest = toml::from_str(&raw).unwrap();
    let mut rules = BTreeMap::new();
    for rule in manifest.reject {
        let path = directory.join("reject").join(rule.file);
        assert!(rules.insert(path, rule.code).is_none());
    }
    for path in paths(&directory.join("pass")) {
        cases.insert(path, None);
    }
    for path in paths(&directory.join("reject")) {
        let code = rules
            .remove(&path)
            .unwrap_or_else(|| panic!("unlisted {path:?}"));
        cases.insert(path, Some(code));
    }
    assert!(rules.is_empty(), "missing specimens {rules:?}");
}

#[test]
fn specimens() {
    let cases = suite();
    let directory = tempfile::tempdir().unwrap();
    scanner::build(directory.path());
    let files = cases.keys().cloned().collect::<Vec<_>>();
    let batch = scanner::records(directory.path(), &files);
    let mut records = batch.split_terminator("done\n");
    let mut refused = 0;
    let mut scanned = 0;
    for (path, code) in cases {
        let source = fs::read_to_string(&path).unwrap();
        let native =
            scanner::tokens(&source, records.next().unwrap()).map_err(|(finding, _)| finding);
        if let Err(finding) = &native {
            assert_eq!(Some(finding.code), code, "manifest for {path:?}");
            refused += 1;
        } else {
            scanned += 1;
        }
        assert_eq!(native, tokenize(&source), "{path:?}");
    }
    assert!(records.next().is_none());
    assert_eq!((refused, scanned), (27, 172));
}
