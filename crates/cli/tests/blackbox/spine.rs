#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const DRIVER: &str = r#"
import ctypes as c
import os
import sys
from pathlib import Path

class Slice(c.Structure):
    _fields_ = [("data", c.c_void_p), ("size", c.c_size_t)]

def view(buffer, size):
    return Slice(c.addressof(buffer), size)

library = c.CDLL(sys.argv[1])
kind = sys.argv[2]
image = (c.c_ubyte * 65536)()
for index in range(len(image)):
    image[index] = 0xA5
count = 0
if kind == "emit":
    packed = Path(sys.argv[3]).read_bytes()
    total = len(packed) // 8
    words = (c.c_uint64 * max(total, 1))()
    for index in range(total):
        words[index] = int.from_bytes(packed[index * 8:(index + 1) * 8], "little")
    emit = getattr(library, "sx$app$emit$emit")
    emit.argtypes = [Slice, Slice]
    emit.restype = c.c_size_t
    count = emit(view(words, total), view(image, len(image)))
else:
    compile = getattr(library, "sx$app$compile$compile")
    compile.argtypes = [Slice, Slice, Slice]
    compile.restype = c.c_size_t
    source = Path(sys.argv[3]).read_bytes()
    data = c.create_string_buffer(source)
    words = (c.c_uint64 * 8192)(*([0xDEAD] * 8192))
    count = compile(view(data, len(source)), view(words, len(words)), view(image, len(image)))
if count:
    assert count <= len(image)
    Path(sys.argv[4]).write_bytes(bytes(image[:count]))
    os.chmod(sys.argv[4], 0o700)
else:
    assert all(byte == 0xA5 for byte in image)
    if kind == "compile":
        assert all(word == 0xDEAD for word in words)
"#;

fn packed(path: &Path, words: &[u64]) {
    let mut bytes = Vec::with_capacity(words.len() * 8);
    for word in words {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn launch(lib: &Path, kind: &str, payload: &Path, output: &Path) -> Option<i32> {
    let run = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(lib)
        .arg(kind)
        .arg(payload)
        .arg(output)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "compiler driver exited with {} for {kind}\n{}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    output
        .is_file()
        .then(|| Command::new(output).status().unwrap().code().unwrap())
}

fn emit(dir: &Path, words: &[u64]) -> Option<i32> {
    let folder = tempfile::tempdir_in(dir).unwrap();
    let payload = folder.path().join("words.bin");
    let output = folder.path().join("program");
    packed(&payload, words);
    execute(&dir.join("emit.so"), &payload, &output)
}

pub(super) fn execute(lib: &Path, payload: &Path, output: &Path) -> Option<i32> {
    launch(lib, "emit", payload, output)
}

fn compile(dir: &Path, source: &str) -> Option<i32> {
    let folder = tempfile::tempdir_in(dir).unwrap();
    let input = folder.path().join("input.sx");
    let output = folder.path().join("program");
    fs::write(&input, source).unwrap();
    launch(&dir.join("compile.so"), "compile", &input, &output)
}

fn escape(value: u64, yes: u64, no: u64) -> Vec<u64> {
    let mut words = vec![
        1, 1, 3, 0, 2, 110, 4, 0, 3, 0, 2, 114, 4, 0, 11, 0, 3, 0, 2, 116, 4, 0, 11, 0, 3, 0, 2,
        48, 4, 0, 11, 0, 3, 0, 2, 92, 4, 0, 11, 0, 3, 0, 2, 34, 4, 0, 11, 0, 3, 0, 2, 39, 4, 0, 11,
        0, 14, 0,
    ];
    words.extend([1, 0, 2, value, 12, 0, 2, yes, 2, no, 13, 0, 14, 0, 15, 1]);
    words
}

fn forward() -> &'static str {
    "pub fn main() -> i64 {\n    first()\n}\n\nfn first() -> i64 {\n    10\n}\n\nfn last() -> i64 {\n    20\n}\n"
}

pub(super) fn escaped() -> String {
    let ascii = fs::read_to_string("../../compiler/ascii.sx").unwrap();
    format!(
        "{ascii}\npub fn main() -> i64 {{\n    switch escape('n') {{\n        true => 37\n        false => 11\n    }}\n}}\n"
    )
}

fn refuse(source: &str) {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("main.sx");
    let output = folder.path().join("program");
    fs::write(&input, source).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(folder.path())
        .args(["build", "main.sx", "-o"])
        .arg(&output)
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(!output.exists());
}

#[test]
fn emitter() {
    let home = Path::new("../..");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let seed = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(home)
        .args(["build", "compiler/emit.sx", "--dylib", "-o"])
        .arg(dir.join("emit.so"))
        .output()
        .unwrap();
    assert!(
        seed.status.success(),
        "{}",
        String::from_utf8_lossy(&seed.stderr)
    );
    assert_eq!(emit(dir, &escape(b'n'.into(), 37, 11)), Some(37));
    assert_eq!(emit(dir, &escape(b'z'.into(), 37, 11)), Some(11));
    assert_eq!(emit(dir, &escape(b'n'.into(), 23, 11)), Some(23));
    assert_eq!(emit(dir, &[1, 0, 2, 19, 14, 0, 15, 0]), Some(19));
    assert_eq!(emit(dir, &[1, 0, 2, 110, 12, 5, 14, 0, 15, 0]), None);
    assert_eq!(emit(dir, &[1, 0, 99, 0, 14, 0, 15, 0]), None);
    let later = [
        1, 0, 12, 1, 14, 0, 1, 0, 2, 10, 14, 0, 1, 0, 2, 20, 14, 0, 15, 0,
    ];
    assert_eq!(emit(dir, &later), Some(10));
    let mut other = later;
    other[3] = 2;
    assert_eq!(emit(dir, &other), Some(20));
    refuse("pub main := () -> i64 {\n    19\n}\n");
    refuse("var x = 1\n");
    refuse("pub fn main() -> i64 {\n    name: i64 = 1\n    name\n}\n");
}

#[test]
fn native() {
    let home = Path::new("../..");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let joint = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(home)
        .args(["build", "compiler/compile.sx", "--dylib", "-o"])
        .arg(dir.join("compile.so"))
        .output()
        .unwrap();
    assert!(
        joint.status.success(),
        "{}",
        String::from_utf8_lossy(&joint.stderr)
    );
    let signature = "pub fn main() -> i64 { 19 }\n";
    for token in ["fn", "main", "(", ")", "->", "i64", "{"] {
        let broken = signature.replacen(token, &format!("\n{token}"), 1);
        refuse(&broken);
        assert_eq!(compile(dir, &broken), None, "{broken}");
    }
    let condition = "pub fn main() -> i64 {\n    switch (true ||\n        false) {\n        true => 37\n        false => 11\n    }\n}\n";
    assert_eq!(compile(dir, condition), Some(37));
    let broken = condition.replace("||\n        false", "\n        || false");
    refuse(&broken);
    assert_eq!(compile(dir, &broken), None);
    let source = escaped();
    assert_eq!(compile(dir, &source), Some(37));
    assert_eq!(
        compile(dir, &source.replace("escape('n')", "escape('z')")),
        Some(11)
    );
    assert_eq!(
        compile(
            dir,
            &source.replace("escape", "allowed").replace("37", "23")
        ),
        Some(23)
    );
    assert_eq!(
        compile(dir, "pub fn main() -> i64 {\n    19\n}\n"),
        Some(19)
    );
    assert_eq!(
        compile(dir, &source.replace("escape('n')", "unknown('n')")),
        None
    );
    assert_eq!(compile(dir, &source.replace("=> 37", "=>")), None);
    assert_eq!(compile(dir, forward()), Some(10));
    assert_eq!(
        compile(dir, &forward().replacen("first()", "last()", 1)),
        Some(20)
    );
    assert_eq!(
        compile(dir, &forward().replace("    10", "    main()")),
        None
    );
    assert_eq!(compile(dir, "pub main := () -> i64 {\n    19\n}\n"), None);
    assert_eq!(compile(dir, "var x = 1\n"), None);
    assert_eq!(
        compile(
            dir,
            "pub fn main() -> i64 {\n    name: i64 = 1\n    name\n}\n"
        ),
        None
    );
}
