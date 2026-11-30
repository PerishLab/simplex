#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use simplex::{Code, Finding, Kind, Token, parser, tokenize};
use std::fs;
use std::path::Path;
use std::process::Command;

const DRIVER: &str = r#"
import ctypes
import sys
from pathlib import Path


class Span(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_size_t), ("end", ctypes.c_size_t)]


scan = getattr(ctypes.CDLL(sys.argv[1]), "sx$app$scan$scan")
scan.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_bool]
scan.restype = Span

source = Path(sys.argv[2]).read_bytes()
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
    if span.kind in (8, 9):
        break
    spaced = span.kind in (1, 2)
    offset = span.end
assert buffer.raw == source + b'z"\0'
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

fn kind(tag: usize) -> Result<Option<Kind>, Code> {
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
        _ => panic!("unknown scanner kind {tag}"),
    }
}

fn tokens(source: &str, records: &str) -> Result<Vec<Token>, (Finding, usize)> {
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
    Ok(tokens)
}

fn scan(directory: &Path, source: &str) -> Result<Vec<Token>, (Finding, usize)> {
    let input = directory.join("input.sx");
    fs::write(&input, source).unwrap();
    let records = output(
        Command::new("python3")
            .args(["-I", "-c", DRIVER])
            .arg(directory.join("scan.so"))
            .arg(input),
    );
    tokens(source, &records)
}

fn compare(directory: &Path, source: &str) {
    let native = scan(directory, source).unwrap();
    let seed = tokenize(source).unwrap();
    assert_eq!(native.len(), seed.len());
    for (actual, expected) in native.iter().zip(&seed) {
        assert_eq!(actual, expected);
    }
    assert_eq!(
        parser::parse(&native).unwrap(),
        parser::parse(&seed).unwrap()
    );
}

#[test]
fn bootstrap() {
    let root = Path::new("../..");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    output(
        Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(root)
            .args(["build", "compiler/scan.sx", "--dylib", "-o"])
            .arg(path.join("scan.so")),
    );
    let source = fs::read_to_string(root.join("compiler/scan.sx")).unwrap();
    compare(path, &source);
    let literals = fs::read_to_string(root.join("cases/lexical/pass/literal.sx")).unwrap();
    compare(path, &literals);
    compare(path, "");
    compare(
        path,
        "one := 1\n\n\ttwo := one << 2\nmark := '\\n'\nname := \"λ\\\"\"",
    );
    compare(path, "nested: Box<Box<Item>> = item");

    for (tail, code) in [("$", Code::Character), ("\"broken", Code::Literal)] {
        let broken = format!("{source}\n\t{tail}");
        let expected = tokenize(&broken).unwrap_err();
        assert_eq!(expected.code, code);
        assert_eq!(scan(path, &broken).unwrap_err(), (expected, broken.len()));
    }
}
