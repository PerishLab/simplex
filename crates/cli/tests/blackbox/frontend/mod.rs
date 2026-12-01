#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

mod daily;
mod fieldadd;
mod files;
mod generations;
mod pipeline;
mod process;

use super::{image, spine};
use std::fs;
use std::path::{Path, PathBuf};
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

const MODULES: &[&str] = &["parse.sx", "cursor.sx", "scan.sx", "ascii.sx"];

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

pub(super) fn build(root: &Path, source: &str, output: &Path) {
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

pub(super) struct Fixture<'a> {
    root: &'a Path,
    pub(super) files: Vec<PathBuf>,
}

impl<'a> Fixture<'a> {
    pub(super) fn stage(root: &'a Path, wrapper: &str, modules: &[&str]) -> Self {
        let entry = root.join("trial.sx");
        let mut files = vec![entry.clone()];
        for name in modules {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::copy(Path::new("../../compiler").join(name), &path).unwrap();
            files.push(path);
        }
        fs::write(entry, wrapper).unwrap();
        Self { root, files }
    }

    pub(super) fn seed(&self, output: &Path) {
        build(self.root, "trial.sx", output);
    }

    fn generate(&self, tool: &image::Tool, blob: &Path) {
        let result = tool.generate(blob, &self.files);
        assert!(
            result.status.success(),
            "image generation exited {} for {:?}\n{}{}",
            result.status,
            self.files,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

fn prepare(root: &Path, wrapper: &str, modules: &[&str]) {
    let fixture = Fixture::stage(root, wrapper, modules);
    fixture.seed(&root.join("seed.so"));
    fixture.generate(&image::Tool::open(), &root.join("generated.bin"));
}

pub(super) fn execute(artifact: &Path, input: &Path, args: &[&str]) -> Vec<u8> {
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

pub(super) fn compare(root: &Path, input: &Path, args: &[&str]) -> Vec<u8> {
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
fn increment() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let program = r#"struct Record {
    byte: u8
}

pub dylib fn run(source: &[u8], at: usize) -> usize {
    let byte: u8 = at.as<u8>()
    let record = Record { byte: byte }
    record.byte += 1
    byte += 1
    switch source[0] == 'f' {
        true => record.byte.into<usize>()
        false => byte.into<usize>()
    }
}
"#;
    prepare(root, program, &[]);
    let input = root.join("input");
    for place in ["field", "local"] {
        fs::write(&input, place).unwrap();
        for (value, expected) in [("0", "1\n"), ("200", "201\n"), ("255", "0\n")] {
            assert_eq!(
                compare(root, &input, &["offset", value]),
                expected.as_bytes()
            );
        }
    }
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
    prepare(root, PARSER, MODULES);
    let emitter = root.join("emit.so");
    build(Path::new("../.."), "compiler/emit.sx", &emitter);
    let escape = spine::escaped();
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
