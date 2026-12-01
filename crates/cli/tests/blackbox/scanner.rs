#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use simplex::{Code, Finding, Kind, Token, parser, tokenize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const DRIVER: &str = r#"
import ctypes
import mmap
import signal
import sys
from pathlib import Path


class Span(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_size_t), ("end", ctypes.c_size_t)]


signal.alarm(30)
signature = ctypes.CFUNCTYPE(Span, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_bool)
artifact = Path(sys.argv[1]).resolve()
if artifact.suffix == ".so":
    owner = ctypes.CDLL(str(artifact))
    scan = signature(("sx$app$scan$scan", owner))
else:
    blob = artifact.read_bytes()
    owner = mmap.mmap(-1, len(blob), prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
    owner.write(blob)
    scan = signature(ctypes.addressof(ctypes.c_char.from_buffer(owner)))

for path in sys.argv[2:]:
    source = Path(path).read_bytes()
    size = len(source)
    buffer = ctypes.create_string_buffer(source + b'z"')
    offset = 0
    spaced = True
    while True:
        span = scan(buffer, size, offset, spaced)
        if span.kind == 0:
            assert span.end == offset == size, (offset, span.end, size)
            break
        assert offset < span.end <= size, (span.kind, offset, span.end, size)
        print(span.kind, span.end, int(spaced))
        if span.kind >= 8:
            break
        spaced = span.kind in (1, 2)
        offset = span.end
    assert buffer.raw == source + b'z"\0'
    print("done")
"#;

fn output(command: &mut Command) -> String {
    let result = command.output().expect("run scanner trial");
    assert!(
        result.status.success(),
        "{:?} exited with {}\n{}",
        command.get_program(),
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

pub(super) fn kind(tag: usize) -> Result<Option<Kind>, Code> {
    match tag {
        1 => Ok(None),
        2 => Ok(Some(Kind::Newline)),
        3 => Ok(Some(Kind::Word)),
        4 => Ok(Some(Kind::Number)),
        5 => Ok(Some(Kind::Symbol)),
        6 => Ok(Some(Kind::Text)),
        7 => Ok(Some(Kind::Byte)),
        8 => Err(Code::Character),
        9 => Err(Code::Literal),
        10 => Err(Code::Comment),
        11 => Err(Code::Semicolon),
        12 => Err(Code::Singleword),
        13 => Err(Code::If),
        14 => Err(Code::While),
        15 => Err(Code::Return),
        16 => Err(Code::Exception),
        17 => Err(Code::Declaration),
        18 => Err(Code::Import),
        19 => Err(Code::Visibility),
        20 => Err(Code::Barrel),
        21 => Err(Code::Macro),
        22 => Err(Code::Assignment),
        23 => Err(Code::Lifetime),
        _ => panic!("unknown scanner kind {tag}"),
    }
}

pub(super) fn tokens(source: &str, records: &str) -> Result<Vec<Token>, (Finding, usize)> {
    let mut tokens = Vec::new();
    let (mut start, mut line, mut column) = (0, 1, 1);
    for record in records.lines() {
        let fields: Vec<usize> = record
            .split_whitespace()
            .map(|field| field.parse().unwrap())
            .collect();
        let &[tag, end, spaced] = fields.as_slice() else {
            panic!("invalid scanner record {record}");
        };
        let kind = kind(tag).map_err(|code| (Finding { code, line, column }, end))?;
        if let Some(kind) = kind {
            tokens.push(Token {
                kind,
                text: source[start..end].into(),
                line,
                column,
                spaced: spaced == 1,
            });
        }
        if kind == Some(Kind::Newline) {
            line += 1;
            column = 1;
        } else {
            column += end - start;
        }
        start = end;
    }
    assert_eq!(start, source.len());
    Ok(tokens)
}

pub(super) fn records(directory: &Path, files: &[PathBuf]) -> String {
    scan(&directory.join("scan.so"), files)
}

pub(super) fn scan(artifact: &Path, files: &[PathBuf]) -> String {
    output(
        Command::new("python3")
            .args(["-I", "-c", DRIVER])
            .arg(artifact)
            .args(files),
    )
}

pub(super) fn build(directory: &Path) {
    let root = Path::new("../..");
    fs::copy(root.join("compiler/scan.sx"), directory.join("scan.sx")).unwrap();
    fs::copy(root.join("compiler/ascii.sx"), directory.join("ascii.sx")).unwrap();
    output(
        Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(directory)
            .args(["build", "scan.sx", "--dylib", "-o", "scan.so"]),
    );
}

struct Trial {
    home: tempfile::TempDir,
}

impl Trial {
    fn open() -> Self {
        let home = tempfile::tempdir().unwrap();
        build(home.path());
        Self { home }
    }

    fn swap() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = Path::new("../..");
        fs::copy(root.join("compiler/scan.sx"), home.path().join("scan.sx")).unwrap();
        let ascii = fs::read_to_string(root.join("compiler/ascii.sx")).unwrap();
        let next = ascii.replacen("value == 'n'", "value == 'q'", 1);
        assert_ne!(next, ascii);
        fs::write(home.path().join("ascii.sx"), next).unwrap();
        output(
            Command::new(env!("CARGO_BIN_EXE_simplex"))
                .current_dir(home.path())
                .args(["build", "scan.sx", "--dylib", "-o", "scan.so"]),
        );
        Self { home }
    }

    fn scan(&self, source: &str) -> Result<Vec<Token>, (Finding, usize)> {
        let input = self.home.path().join("input.sx");
        fs::write(&input, source).unwrap();
        let batch = records(self.home.path(), &[input]);
        tokens(source, batch.strip_suffix("done\n").unwrap())
    }

    fn rows(&self, source: &str) -> Vec<(usize, usize, usize)> {
        let input = self.home.path().join("probe.sx");
        fs::write(&input, source).unwrap();
        records(self.home.path(), &[input])
            .strip_suffix("done\n")
            .unwrap()
            .lines()
            .map(|record| {
                let fields: Vec<usize> = record
                    .split_whitespace()
                    .map(|field| field.parse().unwrap())
                    .collect();
                let &[kind, end, spaced] = fields.as_slice() else {
                    panic!("invalid scanner record {record}");
                };
                (kind, end, spaced)
            })
            .collect()
    }
}

#[test]
fn bootstrap() {
    let root = Path::new("../..");
    let trial = Trial::open();
    let source = fs::read_to_string(root.join("compiler/scan.sx")).unwrap();
    for input in [
        source.as_str(),
        "",
        "const one = 1\n\n\tconst two = one << 2\nconst mark = '\\n'\nconst name = \"λ\\\"\"",
        "const nested: Box<Box<Item>> = item",
    ] {
        let native = trial.scan(input).unwrap();
        let seed = tokenize(input).unwrap();
        assert_eq!(native, seed);
        assert_eq!(
            parser::parse(&native).unwrap(),
            parser::parse(&seed).unwrap()
        );
    }

    for (tail, code) in [
        ("$", Code::Character),
        ("\"broken", Code::Literal),
        ("export", Code::Visibility),
    ] {
        let broken = format!("{source}\n\t\"λ\" {tail}");
        let (finding, end) = trial.scan(&broken).unwrap_err();
        assert_eq!(finding, tokenize(&broken).unwrap_err());
        assert_eq!((finding.code, finding.column, end), (code, 7, broken.len()));
    }
}

#[test]
fn escape() {
    let root = Path::new("../..");
    let original = Trial::open();
    let swapped = Trial::swap();

    assert!(original.rows("").is_empty());
    assert_eq!(original.rows("\"\\q\""), [(9, 2, 1)]);
    assert_eq!(original.rows("\"\\n\""), [(6, 4, 1)]);
    assert_eq!(original.rows(" \"\\q\""), [(1, 1, 1), (9, 3, 1)]);
    assert_eq!(original.rows("\"\\q\"x"), [(9, 2, 1)]);
    assert_eq!(original.rows("a b"), [(3, 1, 1), (1, 2, 0), (3, 3, 1)]);
    assert_eq!(
        original.scan("\"\\n\"").unwrap(),
        tokenize("\"\\n\"").unwrap()
    );
    assert_eq!(
        original.scan("\"\\q\"").unwrap_err().0,
        tokenize("\"\\q\"").unwrap_err()
    );
    assert_eq!(original.scan("a b").unwrap(), tokenize("a b").unwrap());

    assert_eq!(swapped.rows("\"\\q\""), [(6, 4, 1)]);
    assert_eq!(swapped.rows("\"\\n\""), [(9, 2, 1)]);
    assert_eq!(swapped.rows("\"\\n\"x"), [(9, 2, 1)]);
    assert_eq!(original.rows("\"\\q\""), [(9, 2, 1)]);
    assert!(original.scan("\"\\q\"").is_err());
    assert!(swapped.scan("\"\\q\"").is_ok());
    assert!(tokenize("\"\\q\"").is_err());
    assert!(swapped.scan("\"\\n\"").is_err());
    assert!(tokenize("\"\\n\"").is_ok());
    assert_eq!(
        fs::read(swapped.home.path().join("scan.sx")).unwrap(),
        fs::read(root.join("compiler/scan.sx")).unwrap()
    );
}
