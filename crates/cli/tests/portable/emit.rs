use std::fs;
use std::process::Command;

const BRIDGE: &str = r#"import parse
import win

pub dylib fn compile(source: &[u8], words: &var [u64], bytes: &var [u8]) -> usize {
    const count = parse.parse(source, &var words[0..words.len()])
    switch count == 0 {
        true => 0
        false => win.emit(&words[0..count], bytes)
    }
}

pub dylib fn emit(words: &[u64], bytes: &var [u8]) -> usize {
    win.emit(words, bytes)
}
"#;

const DRIVER: &str = r#"
import ctypes as c
import os
import subprocess
import sys
from pathlib import Path

class Slice(c.Structure):
    _fields_ = [('data', c.c_void_p), ('size', c.c_size_t)]

def view(buffer):
    return Slice(c.addressof(buffer), len(buffer))

lib = c.CDLL(str(Path(sys.argv[1]).resolve()))
compile = getattr(lib, 'sx$app$bridge$compile')
compile.argtypes = [Slice, Slice, Slice]
compile.restype = c.c_size_t
emit = getattr(lib, 'sx$app$bridge$emit')
emit.argtypes = [Slice, Slice]
emit.restype = c.c_size_t
escape = Path('ascii.sx').read_text() + '''
pub fn main() -> i64 {
    switch escape('n') {
        true => 37
        false => 11
    }
}
'''
forward = 'pub fn main() -> i64 { first() }\nfn first() -> i64 { 10 }\nfn last() -> i64 { 20 }\n'
def generate(source, room):
    data = (c.c_ubyte * len(source)).from_buffer_copy(source.encode())
    words = (c.c_uint64 * 256)(*([0xdead] * 256))
    image = (c.c_ubyte * room)(*([0xa5] * room))
    size = compile(view(data), view(words), view(image))
    assert size <= room and bytes(image[size:]) == b'\xa5' * (room-size)
    return bytes(image[:size]), list(words)

seen = set()
for source, code in [(escape, 37), (escape.replace("escape('n')", "escape('z')"), 11),
                     (escape.replace('escape', 'escaped').replace('37', '23'), 23),
                     (forward, 10), (forward.replace('{ first() }', '{ last() }'), 20)]:
    image, _ = generate(source, 65536)
    assert image[:2] == b'MZ' and image not in seen
    seen.add(image)
    assert generate(source, len(image))[0] == image
    assert not generate(source, len(image)-1)[0]
    if os.name == 'nt':
        path = Path(f'program-{code}.exe').resolve()
        path.write_bytes(image)
        assert subprocess.run([str(path)], timeout=5).returncode == code
image, words = generate('pub main := () -> i64 { 19 }\n', 4096)
assert not image and words == [0xdead] * 256
for ir in ([], [1,0,12,9,14,0,15,0], [1,0,99,0,14,0,15,0]):
    words = (c.c_uint64 * len(ir))(*ir)
    image = (c.c_ubyte * 4096)(*([0xa5] * 4096))
    assert not emit(view(words), view(image)) and bytes(image) == b'\xa5' * 4096
"#;

#[test]
fn scalar() {
    let dir = tempfile::tempdir().unwrap();
    for file in fs::read_dir("../../compiler").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "sx") {
            fs::copy(&path, dir.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    fs::write(dir.path().join("bridge.sx"), BRIDGE).unwrap();
    let library = if cfg!(windows) {
        "bridge.dll"
    } else {
        "bridge.so"
    };
    let build = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir(dir.path())
        .args(["build", "--dylib", "bridge.sx", "-o", library])
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let python = if cfg!(windows) { "python" } else { "python3" };
    let run = Command::new(python)
        .current_dir(dir.path())
        .args(["-I", "-c", DRIVER, library])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}
