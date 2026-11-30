#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use super::super::{image, spine};
use super::{Fixture, PARSER};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) const EMITTER: &str = r#"import emit

pub dylib fn run(words: &[u64], bytes: &var [u8]) -> usize {
    emit.emit(words, bytes)
}
"#;

pub(super) const MODULES: &[&str] = &["emit.sx", "elf.sx", "intel.sx", "ir.sx"];

const DRIVER: &str = r#"
import ctypes as c
import mmap
import signal
import subprocess
import sys
from pathlib import Path

word = c.c_size_t
abi = c.CFUNCTYPE(word, c.c_void_p, word, c.c_void_p, word)

def load(kind, name):
    if kind == "seed":
        library = c.CDLL(name)
        return abi(("sx$app$trial$run", library)), library
    blob = Path(name).read_bytes()
    memory = mmap.mmap(-1, len(blob), prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
    memory.write(blob)
    address = c.addressof(c.c_char.from_buffer(memory))
    return abi(address), memory

def parse(parser, data, size, capacity):
    marker = 0xDEADBEEFCAFEBABE
    words = (c.c_uint64 * (capacity + 2))(*([marker] * (capacity + 2)))
    address = c.addressof(words) + c.sizeof(c.c_uint64)
    count = parser(data, size, address, capacity)
    assert count <= capacity, (count, capacity)
    assert words[0] == marker and words[1 + count:] == [marker] * (capacity + 1 - count)
    return words, address, count

def emit(emitter, address, count, capacity):
    marker = 0xA5
    blob = (c.c_ubyte * (capacity + 2))()
    c.memset(blob, marker, len(blob))
    before = c.string_at(address, count * c.sizeof(c.c_uint64))
    size = emitter(address, count, c.addressof(blob) + 1, capacity)
    assert size <= capacity, (size, capacity)
    assert blob[0] == marker and blob[1 + size:] == [marker] * (capacity + 1 - size)
    assert c.string_at(address, len(before)) == before
    return bytes(blob[1:1 + size])

def refuse(emitter, words, count, capacity):
    address = c.addressof(words) + c.sizeof(c.c_uint64)
    assert emit(emitter, address, 0, capacity) == b""
    assert emit(emitter, address, count - 1, capacity) == b""
    for index in (1, count):
        previous = words[index]
        words[index] = 0xFFFFFFFFFFFFFFFF
        assert emit(emitter, address, count, capacity) == b""
        words[index] = previous

def trial(parser, emitter, path):
    source = path.read_bytes()
    data = c.create_string_buffer(source + b"x")
    words, address, count = parse(parser, data, len(source), 128)
    if count == 0:
        assert data.raw == source + b"x\0"
        print("rejected")
        return
    payload = emit(emitter, address, count, 65536)
    assert payload.startswith(b"\x7fELF")
    assert emit(emitter, address, count, len(payload)) == payload
    assert emit(emitter, address, count, len(payload) - 1) == b""
    malformed = type(words).from_buffer_copy(words)
    refuse(emitter, malformed, count, len(payload))
    assert words[0] == words[-1] == 0xDEADBEEFCAFEBABE

    exact, _, used = parse(parser, data, len(source), count)
    assert used == count and exact[1:1 + used] == words[1:1 + count]
    assert parse(parser, data, len(source), count - 1)[2] == 0
    assert data.raw == source + b"x\0"

    Path(path.stem + ".ir").write_bytes(c.string_at(address, count * c.sizeof(c.c_uint64)))
    program = Path(path.stem + ".elf").resolve()
    program.write_bytes(payload)
    program.chmod(0o700)
    print(subprocess.run([program]).returncode)

signal.alarm(30)
kind, parser, emitter, *inputs = sys.argv[1:]
parser, source = load(kind, parser)
emitter, target = load(kind, emitter)
for name in inputs:
    try:
        trial(parser, emitter, Path(name))
    except Exception as error:
        raise RuntimeError(name) from error
"#;

pub(super) fn inputs(root: &Path) -> Vec<(PathBuf, Option<i32>)> {
    let escape = spine::escaped();
    [
        ("nineteen", "pub fn main() -> i64 { 19 }\n", Some(19)),
        ("thirtyseven", "pub fn main() -> i64 { 37 }\n", Some(37)),
        (
            "forward",
            "pub fn main() -> i64 { answer() }\n\nfn answer() -> i64 { 23 }\n",
            Some(23),
        ),
        ("escape", &escape, Some(37)),
        (
            "ordinary",
            &escape.replace("escape('n')", "escape('z')"),
            Some(11),
        ),
        (
            "entry",
            "fn decoy() -> i64 { 41 }\n\npub fn main() -> i64 { 53 }\n",
            Some(53),
        ),
        ("unknown", "pub fn main() -> i64 { unknown() }\n", None),
        ("incomplete", "pub fn main() -> i64 { 19\n", None),
    ]
    .into_iter()
    .map(|(name, source, status)| {
        let input = root.join(format!("{name}.sx"));
        fs::write(&input, source).unwrap();
        (input, status)
    })
    .collect()
}

pub(super) fn run(root: &Path, kind: &str, images: [&Path; 2], cases: &[(PathBuf, Option<i32>)]) {
    let result = Command::new("python3")
        .current_dir(root)
        .env_clear()
        .args(["-I", "-c", DRIVER, kind])
        .args(images)
        .args(cases.iter().map(|(input, _)| input))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{kind} child exited {}\n{}",
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8(result.stdout).unwrap();
    let records = output.lines().collect::<Vec<_>>();
    assert_eq!(records.len(), cases.len(), "{kind}");
    for ((input, expected), record) in cases.iter().zip(records) {
        let expected = expected.map_or_else(|| "rejected".to_owned(), |code| code.to_string());
        assert_eq!(record, expected, "{kind} {input:?}");
    }
}

pub(super) fn compare(native: &Path, seed: &Path, cases: &[(PathBuf, Option<i32>)]) {
    for (input, status) in cases {
        for suffix in ["ir", "elf"] {
            let name = input.with_extension(suffix);
            let name = name.file_name().unwrap();
            let artifact = native.join(name);
            let reference = seed.join(name);
            if status.is_some() {
                assert_eq!(
                    fs::read(artifact).unwrap(),
                    fs::read(reference).unwrap(),
                    "{name:?}"
                );
            } else {
                assert!(!artifact.exists() && !reference.exists(), "{name:?}");
            }
        }
    }
}

#[test]
fn runtime() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = root.join("parser");
    let target = root.join("emitter");
    let native = root.join("native");
    let seed = root.join("seed");
    for path in [&source, &target, &native, &seed] {
        fs::create_dir(path).unwrap();
    }
    let parser = Fixture::stage(&source, PARSER, super::MODULES);
    let emitter = Fixture::stage(&target, EMITTER, MODULES);
    let tool = image::Tool::open();
    let cases = inputs(root);

    let parse = native.join("parser.bin");
    let emit = native.join("emitter.bin");
    parser.generate(&tool, &parse);
    emitter.generate(&tool, &emit);
    run(&native, "native", [&parse, &emit], &cases);

    let parse = seed.join("parser.so");
    let emit = seed.join("emitter.so");
    parser.seed(&parse);
    emitter.seed(&emit);
    run(&seed, "seed", [&parse, &emit], &cases);
    compare(&native, &seed, &cases);
}
