#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const DRIVER: &str = r#"
import ctypes as c
import mmap
import sys
from pathlib import Path

class Slice(c.Structure):
    _fields_ = [("data", c.c_void_p), ("size", c.c_size_t)]

def view(buffer, size):
    return Slice(c.addressof(buffer), size)

library = c.CDLL(sys.argv[1])
routine = getattr(library, "sx$app$compile$routine")
compile = getattr(library, "sx$app$compile$compile")
routine.argtypes = compile.argtypes = [Slice, Slice, Slice]
routine.restype = compile.restype = c.c_size_t
source = Path(sys.argv[2]).read_bytes()
data = c.create_string_buffer(source)
words = (c.c_uint64 * 8192)(*([0xDEAD] * 8192))
image = (c.c_ubyte * 65536)()
for index in range(len(image)):
    image[index] = 0xA5
kind = sys.argv[3]
entry = compile if kind == "scalar" else routine
count = entry(view(data, len(source)), view(words, len(words)), view(image, len(image)))
if kind == "scalar" or count == 0:
    assert count == 0, count
    assert all(word == 0xDEAD for word in words)
    assert all(byte == 0xA5 for byte in image)
    print("refused")
else:
    assert count <= len(image)
    assert all(image[index] == 0xA5 for index in range(count, len(image)))
    assert words[len(words) - 1] == 0xDEAD
    memory = mmap.mmap(-1, 8192, prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
    memory.write(bytes(image[:count]))
    address = c.addressof(c.c_char.from_buffer(memory))
    call = c.CFUNCTYPE(c.c_uint64, c.c_void_p, c.c_uint64, c.c_uint64)(address)
    payload = Path(sys.argv[4]).read_bytes()
    cursor = 0
    while cursor < len(payload):
        start = int.from_bytes(payload[cursor:cursor + 8], "little")
        seen = int.from_bytes(payload[cursor + 8:cursor + 16], "little")
        stored = int.from_bytes(payload[cursor + 16:cursor + 24], "little")
        cursor += 24
        block = payload[cursor:cursor + stored]
        cursor += stored
        assert len(block) == stored
        raw = c.create_string_buffer(block)
        print(call(raw, seen, start))
"#;

fn portion(text: &str) -> &str {
    let start = text.find("fn peek(").expect("peek");
    let end = text.find("\nfn matches(").expect("matches");
    &text[start..end]
}

fn wrapped(text: &str) -> String {
    let mut source = String::from(portion(text));
    if !source.ends_with('\n') {
        source.push('\n');
    }
    source.push_str(
        "pub dylib fn probe(source: &[u8], start: usize) -> usize {\n    tail(source, start)\n}\n",
    );
    source
}

fn pack(items: &[(u64, u64, &[u8])]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (start, seen, data) in items {
        bytes.extend(start.to_le_bytes());
        bytes.extend(seen.to_le_bytes());
        bytes.extend(u64::try_from(data.len()).unwrap().to_le_bytes());
        bytes.extend(*data);
    }
    bytes
}

fn ask(dir: &Path, source: &str, kind: &str, payload: &[u8]) -> String {
    let input = dir.join("input.sx");
    let cases = dir.join("cases.bin");
    fs::write(&input, source).unwrap();
    fs::write(&cases, payload).unwrap();
    let run = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(dir.join("compile.so"))
        .arg(&input)
        .arg(kind)
        .arg(&cases)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{kind} exited with {}\n{}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn slices() {
    let root = Path::new("../..");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let built = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(root)
        .args(["build", "compiler/compile.sx", "--dylib", "-o"])
        .arg(dir.join("compile.so"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let text = fs::read_to_string(root.join("compiler/scan.sx")).unwrap();
    let source = wrapped(&text);
    assert!(source.contains("fn peek("));
    assert!(source.contains("fn alnum("));
    assert!(source.contains("fn tail("));
    assert!(!portion(&text).contains("fn matches("));
    let cases = pack(&[
        (0, 0, b"abc"),
        (4, 8, &[0xff, 0x00, 0x20, 0x21, b'A', b'b', b'_', b'9']),
        (0, 4, b"Ab_9"),
        (0, 3, b"Ab!"),
        (0, 3, &[b'A', 0xff, b'9']),
    ]);
    assert_eq!(ask(dir, &source, "run", &cases), "0\n8\n4\n2\n1\n");
    let marked = source.replacen("value == '_'", "value == '!'", 1);
    assert_ne!(marked, source);
    assert_eq!(ask(dir, &marked, "run", &pack(&[(0, 4, b"Ab_9")])), "2\n");
    let broken = source.replacen("tail(source, start)", "tail(", 1);
    assert_eq!(ask(dir, &broken, "run", &[]), "refused\n");
    assert_eq!(ask(dir, &source, "scalar", &[]), "refused\n");
}
