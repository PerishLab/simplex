#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::process::Command;

const DRIVER: &str = r#"
import ctypes
import hashlib
import random
import sys

digest = getattr(ctypes.CDLL(sys.argv[1]), "sx$app$digest$digest")
digest.argtypes = [ctypes.c_void_p, ctypes.c_size_t] * 2
digest.restype = ctypes.c_bool
rng = random.Random(81)
lengths = [0, 1, 55, 56, 63, 64, 65, 119, 120, 127, 128, 129, 4096]
lengths.extend(rng.randrange(8192) for _ in range(16))

for message in [b"abc"] + [rng.randbytes(length) for length in lengths]:
    source = ctypes.create_string_buffer(b"!" + message + b"?")
    expected = hashlib.sha256(message).digest()
    for size in (31, 32, 37):
        buffer = ctypes.create_string_buffer(b"!" * (size + 2))
        before = buffer.raw
        ok = digest(ctypes.byref(source, 1), len(message), ctypes.byref(buffer, 1), size)
        assert ok == (size >= 32), (len(message), size)
        after = before[:1] + expected + before[33:] if ok else before
        assert buffer.raw == after, (len(message), size)
        assert source.raw == b"!" + message + b"?\x00"
"#;

#[test]
fn digest() {
    let directory = tempfile::tempdir().unwrap();
    let library = directory.path().join("digest.so");
    let build = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir("../..")
        .args(["build", "compiler/digest.sx", "--dylib", "-o"])
        .arg(&library)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let trial = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(library)
        .status()
        .unwrap();
    assert!(trial.success());
}
