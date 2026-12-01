#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

mod edges;
mod native;

use super::scanner;
use serde::Deserialize;
use simplex::{Code, Finding, surface, tokenize};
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

#[derive(Debug, PartialEq, Eq)]
enum Stage {
    Scan(Finding),
    Surface(Finding),
    Clean,
}

impl Stage {
    fn seed(source: &str) -> Self {
        match tokenize(source) {
            Err(finding) => Self::Scan(finding),
            Ok(tokens) => match surface::check(&tokens) {
                Err(finding) => Self::Surface(finding),
                Ok(()) => Self::Clean,
            },
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Scan(finding) => format!("scan {finding}"),
            Self::Surface(finding) => format!("surface {finding}"),
            Self::Clean => "clean".into(),
        }
    }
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

fn compare(path: &Path, record: &str) -> Stage {
    let source = fs::read_to_string(path).unwrap();
    let stage = Stage::seed(&source);
    assert_eq!(native::stage(&source, record), stage, "{path:?}");
    stage
}

#[test]
fn layers() {
    let directory = tempfile::tempdir().unwrap();
    let suite = suite();
    let cases = edges::stage(directory.path());
    let mut files = suite.keys().cloned().collect::<Vec<_>>();
    files.extend(cases.iter().map(|(path, _)| path.clone()));
    let batch = native::records(directory.path(), &files);
    let mut records = batch.lines();

    let mut counts = [0; 3];
    for (path, code) in suite {
        match compare(&path, records.next().unwrap()) {
            Stage::Scan(finding) => {
                assert_eq!(Some(finding.code), code, "manifest for {path:?}");
                counts[0] += 1;
            }
            Stage::Surface(finding) => {
                assert_eq!(Some(finding.code), code, "manifest for {path:?}");
                counts[1] += 1;
            }
            Stage::Clean => counts[2] += 1,
        }
    }
    assert_eq!(counts, [27, 10, 162]);
    for (path, expected) in cases {
        assert_eq!(
            compare(&path, records.next().unwrap()).label(),
            expected,
            "{path:?}"
        );
    }
    assert!(records.next().is_none());
}
