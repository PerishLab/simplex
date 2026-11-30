use super::layout;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const DRIVER: &str = r#"
import ctypes as c
import hashlib
import struct
import sys
from pathlib import Path

library, source, target, offset = sys.argv[1:]
entry = int(offset)
code = Path(source).read_bytes()

def measure(length):
    text = (1024 + length + 16383) // 16384 * 16384
    prefix = text + 96
    count = (prefix + 16383) // 16384
    return prefix + 116 + count * 32

size = measure(len(code))
emit = getattr(c.CDLL(library), "sx$app$mach$emit")
emit.argtypes = [c.c_void_p, c.c_size_t, c.c_size_t, c.c_void_p, c.c_size_t]
emit.restype = c.c_size_t
sourcebuf = c.create_string_buffer(code)
output = c.create_string_buffer(b"\xa5" * (size + 18))

def run(count, start, capacity):
    return emit(sourcebuf, count, start, c.byref(output, 1), capacity)

untouched = output.raw
ceiling = 0xFFFFBC00
for count, start, capacity in [
    (0, 0, size),
    (len(code), len(code), size),
    (len(code), len(code) + 1, size),
    (len(code), 1, size),
    (len(code), 2, size),
    (6, 0, size),
    (len(code), entry, 0),
    (len(code), entry, size - 1),
    (ceiling + 4, 0, size),
    (c.c_size_t(-1).value, 0, size),
]:
    assert run(count, start, capacity) == 0, (count, start, capacity)
    assert output.raw == untouched

def once(capacity):
    c.memset(c.byref(output, 1), 0xA5, capacity)
    wrote = run(len(code), entry, capacity)
    assert wrote == size
    assert output.raw[:1] == untouched[:1]
    assert output.raw[size + 1:] == untouched[size + 1:]
    assert sourcebuf.raw == code + b"\x00"
    return output.raw[1:size + 1]

blob = once(size)
assert once(size + 16) == blob
assert blob[368:384] == hashlib.sha256(struct.pack("<Q", entry) + code).digest()[:16]
prefix = struct.unpack_from("<I", blob, 632)[0]
count = (prefix + 16383) // 16384
for index in range(count):
    start = index * 16384
    finish = min(start + 16384, prefix)
    slot = prefix + 116 + index * 32
    assert blob[slot:slot + 32] == hashlib.sha256(blob[start:finish]).digest()
Path(target).write_bytes(blob)
"#;

struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn open() -> Self {
        Self(tempfile::tempdir().expect("tempdir"))
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
}

fn build(sandbox: &Sandbox) {
    let result = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir("../..")
        .args(["build", "compiler/mach.sx", "--dylib", "-o"])
        .arg(sandbox.join("mach.so"))
        .output()
        .expect("build writer");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn fill(entry: usize, length: usize, tail: &[u8]) -> Vec<u8> {
    let nop = [0x1f, 0x20, 0x03, 0xd5];
    let mut code = Vec::with_capacity(length);
    while code.len() + nop.len() <= entry {
        code.extend_from_slice(&nop);
    }
    code.extend_from_slice(tail);
    while code.len() + nop.len() <= length {
        code.extend_from_slice(&nop);
    }
    assert_eq!(code.len(), length);
    code
}

fn generate(sandbox: &Sandbox, code: &[u8], entry: usize) -> layout::Image {
    let input = sandbox.join("code");
    fs::write(&input, code).expect("code");
    let target = sandbox.join("image");
    let result = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(sandbox.join("mach.so"))
        .arg(input)
        .arg(&target)
        .arg(entry.to_string())
        .output()
        .expect("exercise writer");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    layout::Image::open(&target)
}

#[test]
fn executable() {
    let sandbox = Sandbox::open();
    build(&sandbox);
    let small = [0x20, 0x02, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6];
    let early = [0x60, 0x06, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6];
    let mid = [0xe0, 0x04, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6];
    let wide = [0x20, 0x09, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6];
    let page = [0x20, 0x0c, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6];
    let shared = fill(64, 72, &small);
    let mut seen = Vec::new();
    for (entry, code) in [
        (0usize, small.to_vec()),
        (12, fill(12, 20, &early)),
        (512, fill(512, 520, &mid)),
        (4100, fill(4100, 4108, &wide)),
        (1024, fill(1024, 15364, &small)),
        (16384, fill(16384, 16392, &page)),
        (0, shared.clone()),
        (64, shared.clone()),
    ] {
        let image = generate(&sandbox, &code, entry);
        layout::inspect(&image, &code, entry);
        seen.push(image.bytes[368..384].to_vec());
    }
    assert_ne!(seen[6], seen[7]);
}
