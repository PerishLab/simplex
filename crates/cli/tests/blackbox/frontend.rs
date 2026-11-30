#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use super::{image, spine};
use std::fs;
use std::path::Path;
use std::process::Command;

const CURSOR: &str = r#"import cursor

pub dylib fn run(source: &[u8], at: usize) -> usize {
    let view = cursor.next(source, cursor.Site { at: at, gap: false })
    view.mark.end
}
"#;

const PARSER: &str = r#"import parse

pub dylib fn run(source: &[u8], words: &var [u64]) -> usize {
    parse.parse(source, words)
}
"#;

const EXEC: &str = r#"
import ctypes as c
import mmap
import signal
import sys
from pathlib import Path

signal.alarm(30)
name, path, kind, *args = sys.argv[1:]
source = Path(path).read_bytes()
data = c.create_string_buffer(source + b"x")
word = c.c_size_t
tail = [word] if kind == "offset" else [c.c_void_p, word]
signature = c.CFUNCTYPE(word, c.c_void_p, word, *tail)
if name.endswith(".so"):
    run = signature(("sx$app$trial$run", c.CDLL(name)))
else:
    blob = Path(name).read_bytes()
    memory = mmap.mmap(-1, len(blob), prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
    memory.write(blob)
    run = signature(c.addressof(c.c_char.from_buffer(memory)))

if kind == "offset":
    print(run(data, len(source), int(args[0])))
else:
    def parse(capacity):
        marker = 0xDEADBEEFCAFEBABE
        words = (c.c_uint64 * (capacity + 1))(*([marker] * (capacity + 1)))
        count = run(data, len(source), words, capacity)
        assert 0 <= count <= capacity, (count, capacity)
        assert words[count:] == [marker] * (capacity + 1 - count)
        return c.string_at(words, count * 8)

    ir = parse(128)
    if ir:
        length = len(ir) // 8
        assert parse(length) == ir
        assert parse(length - 1) == b""
    sys.stdout.buffer.write(ir)
assert data.raw == source + b"x\0"
"#;

fn build(root: &Path, source: &str, output: &Path) {
    let result = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(root)
        .args(["build", source, "--dylib", "-o"])
        .arg(output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{source}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn prepare(root: &Path, wrapper: &str, modules: &[&str]) {
    let entry = root.join("trial.sx");
    let mut files = vec![entry.clone()];
    for name in modules {
        let path = root.join(name);
        fs::copy(Path::new("../../compiler").join(name), &path).unwrap();
        files.push(path);
    }
    fs::write(entry, wrapper).unwrap();
    build(root, "trial.sx", &root.join("seed.so"));
    let result = image::Tool::open().generate(&root.join("generated.bin"), &files);
    assert!(
        result.status.success(),
        "image generation exited {} for {modules:?}\n{}",
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
}

fn execute(artifact: &Path, input: &Path, args: &[&str]) -> Vec<u8> {
    let result = Command::new("python3")
        .args(["-I", "-c", EXEC])
        .arg(artifact)
        .arg(input)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "loaded {artifact:?} with {args:?} and exited {} for {:?}\n{}",
        result.status,
        fs::read_to_string(input).unwrap(),
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn compare(root: &Path, input: &Path, args: &[&str]) -> Vec<u8> {
    let seed = execute(&root.join("seed.so"), input, args);
    let native = execute(&root.join("generated.bin"), input, args);
    assert_eq!(native, seed, "{}", fs::read_to_string(input).unwrap());
    native
}

#[test]
fn cursor() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    prepare(root, CURSOR, &["cursor.sx", "scan.sx", "ascii.sx"]);
    let input = root.join("input.sx");
    for (source, at, end) in [
        ("  hi+7", "0", "4"),
        ("  hi+7", "4", "5"),
        ("", "0", "0"),
        (" \n  ", "0", "4"),
    ] {
        fs::write(&input, source).unwrap();
        let result = compare(root, &input, &["offset", at]);
        assert_eq!(result, format!("{end}\n").as_bytes(), "{source:?}");
    }
}

#[test]
fn integers() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = r#"pub dylib fn run(source: &[u8], at: usize) -> usize {
    let next: u8 = source[at]
    next -= 1
    next.into<usize>()
}
"#;
    prepare(root, source, &[]);
    let input = root.join("input");
    fs::write(&input, [0, 1, 2]).unwrap();
    for (at, expected) in [("0", "255\n"), ("1", "0\n"), ("2", "1\n")] {
        assert_eq!(compare(root, &input, &["offset", at]), expected.as_bytes());
    }

    let narrow = r#"pub dylib fn run(source: &[u8], at: usize) -> usize {
    let value: u8 = 256
    value.into<usize>() + source[at].into<usize>()
}
"#;
    prepare(root, narrow, &[]);
    assert_eq!(compare(root, &input, &["offset", "0"]), b"0\n");
}

#[test]
fn coercions() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let entry = root.join("trial.sx");
    let blob = root.join("invalid.bin");
    let tool = image::Tool::open();
    for (from, to) in [("u64", "usize"), ("usize", "u64")] {
        for value in ["value", "256 + value", "value + 256"] {
            let source = format!("pub dylib fn run(value: {from}) -> {to} {{ {value} }}\n");
            fs::write(&entry, &source).unwrap();
            let seed = Command::new(env!("CARGO_BIN_EXE_simplex"))
                .current_dir(root)
                .args(["build", "trial.sx", "--dylib", "-o", "invalid.so"])
                .output()
                .unwrap();
            assert!(!seed.status.success(), "{source}");
            assert!(String::from_utf8_lossy(&seed.stderr).contains("model.coercion"));
            let native = tool.generate(&blob, &[&entry]);
            assert_eq!(native.status.code(), Some(2), "{source}");
            assert!(!blob.exists());
        }
    }
}

#[test]
fn parser() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    prepare(
        root,
        PARSER,
        &["parse.sx", "cursor.sx", "scan.sx", "ascii.sx"],
    );
    let emitter = root.join("emit.so");
    build(Path::new("../.."), "compiler/emit.sx", &emitter);
    let ascii = fs::read_to_string(root.join("ascii.sx")).unwrap();
    let escape = format!(
        "{ascii}\npub fn main() -> i64 {{\n    switch escape('n') {{\n        true => 37\n        false => 11\n    }}\n}}\n"
    );
    let input = root.join("input.sx");
    let payload = root.join("words.bin");
    let output = root.join("program");
    for (source, count, status) in [
        ("pub fn main() -> i64 { 19 }\n", 8, Some(19)),
        ("pub fn main() -> i64 { 37 }\n", 8, Some(37)),
        (
            "pub fn main() -> i64 { answer() }\n\nfn answer() -> i64 { 23 }\n",
            14,
            Some(23),
        ),
        (&escape, 74, Some(37)),
        (&escape.replace("escape('n')", "escape('z')"), 74, Some(11)),
        ("pub fn main() -> i64 { unknown() }\n", 0, None),
        ("pub fn main() -> i64 { 19\n", 0, None),
    ] {
        fs::write(&input, source).unwrap();
        let ir = compare(root, &input, &["parser"]);
        assert_eq!(ir.len(), count * 8, "{source}");
        if status.is_some() {
            fs::write(&payload, ir).unwrap();
            assert_eq!(
                spine::execute(&emitter, &payload, &output),
                status,
                "{source}"
            );
            fs::remove_file(&output).unwrap();
        }
    }
}
