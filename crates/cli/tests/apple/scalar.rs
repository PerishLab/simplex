use std::process::Command;

const DRIVER: &str = r#"
import ctypes as c
import platform
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(sys.argv[1])
emit = getattr(c.CDLL(str(root / sys.argv[2])), "sx$app$arm$emit")
emit.argtypes = [c.c_void_p, c.c_size_t, c.c_void_p, c.c_size_t]
emit.restype = c.c_size_t

def generate(words, capacity):
    source = (c.c_uint64 * len(words))(*words)
    guard = b'\xa5' * (capacity + 2)
    output = c.create_string_buffer(guard)
    size = emit(source, len(words), c.byref(output, 1), capacity)
    assert tuple(source) == tuple(words)
    assert size <= capacity
    assert output.raw[:1] == guard[:1] and output.raw[size+1:-1] == guard[size+1:]
    return output.raw[1:size+1]

def program(words, expected):
    blob = generate(words, 32768)
    assert blob[:4] == bytes.fromhex("cffaedfe")
    assert generate(words, len(blob)) == blob
    if platform.system() == "Darwin":
        with tempfile.TemporaryDirectory(dir=root) as folder:
            path = Path(folder) / "program"
            path.write_bytes(blob)
            path.chmod(0o700)
            assert subprocess.run([path]).returncode == expected
    return blob

forward = [1,0, 12,1, 14,0, 1,0, 2,10, 14,0, 1,0, 2,20, 14,0, 15,0]
def destination(blob):
    entry = struct.unpack_from("<Q", blob, 416)[0]
    length = struct.unpack_from("<Q", blob, 216)[0]
    for pc in range(entry, 1024 + length, 4):
        ins, = struct.unpack_from("<I", blob, pc)
        if ins >> 26 == 0x25:
            disp = (ins & 0x03ffffff) << 2
            if disp & 0x08000000:
                disp -= 0x10000000
            return pc + disp
    raise AssertionError("missing BL")

first = program(forward, 10)
forward[3] = 2
last = program(forward, 20)
assert destination(first) < destination(last)
forward[-1] = 1
other = program(forward, 10)
assert struct.unpack_from("<Q", other, 416)[0] == destination(first)
for capacity in (0, 1, 12, len(other)-1):
    assert not generate(forward, capacity)
for broken in (forward[:-1], [1,0, 12,99, 14,0, 15,0], [1,0, 13,0, 14,0, 15,0]):
    assert not generate(broken, 32768)

high = 0xfedcba9876543210
low = high & 0x7fffffffffffffff
for op, predicate in enumerate((int.__eq__, int.__ne__, int.__lt__, int.__le__,
                                int.__gt__, int.__ge__), 4):
    for left, right in ((high, high), (low, high), (high, low)):
        words = [1,1, 3,0, 2,right, op,0, 14,0,
                 1,0, 2,left, 12,0, 2,37, 2,11, 13,0, 14,0, 15,1]
        blob = program(words, 37 if predicate(left, right) else 11)
        condition = (1, 0, 2, 8, 9, 3)[op - 4]
        length, start = struct.unpack_from("<QI", blob, 216)
        code = struct.iter_unpack("<I", blob[start:start+length])
        assert (0x9a9f07e0 | condition << 12,) in code

for bit in (0, 16, 32, 48):
    neighbor = high ^ (1 << bit)
    program([1,0, 2,high, 2,neighbor, 5,0, 14,0, 15,0], 1)

for op in (10, 11):
    for left, right in ((0, 0), (0, 1), (1, 0), (1, 1)):
        words = [1,0, 2,left, 2,right, op,0, 14,0, 15,0]
        program(words, (left & right) if op == 10 else (left | right))

nested = [1,1, 3,0, 12,1, 3,0, 4,0, 14,0, 1,1, 3,0, 14,0,
          1,0, 2,high, 12,0, 2,37, 2,11, 13,0, 14,0, 15,2]
program(nested, 37)
"#;

#[test]
fn scalar() {
    let folder = tempfile::tempdir().expect("tempdir");
    let library = if cfg!(target_os = "macos") {
        "arm.dylib"
    } else {
        "arm.so"
    };
    let build = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir("../..")
        .args(["build", "compiler/arm.sx", "--dylib", "-o"])
        .arg(folder.path().join(library))
        .output()
        .expect("build arm emitter");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(folder.path())
        .arg(library)
        .output()
        .expect("exercise arm emitter");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}
