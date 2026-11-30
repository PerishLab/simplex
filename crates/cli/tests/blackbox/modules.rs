#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::process::Command;

const DRIVER: &str = r#"
import ctypes
from pathlib import Path
import signal
import subprocess
import sys


Word = ctypes.c_size_t


class File(ctypes.Structure):
    _fields_ = [(name, Word) for name in ("path", "start", "source", "end")]


class Slice(ctypes.Structure):
    _fields_ = [("address", ctypes.c_void_p), ("size", Word)]

    @classmethod
    def borrow(cls, array):
        return cls(ctypes.cast(array, ctypes.c_void_p), len(array))


library = ctypes.CDLL(sys.argv[2])
walk = getattr(library, "sx$app$modules$walk")
walk.argtypes = [Slice, Slice, Word, Slice]
walk.restype = Word


def trial(sources, entry, expected, status=0, offset=0):
    names = list(sources)
    rows = []
    data = bytearray()
    for name, source in sources.items():
        path = len(data)
        data.extend(name.encode())
        start = len(data)
        data.extend(source)
        rows.append(File(path, start, start, len(data)))
    files = (File * len(rows))(*rows)
    text = (ctypes.c_ubyte * len(data)).from_buffer(data)
    size = 4 * len(rows) + 3
    memory = (Word * (size + 1))(*([999] * (size + 1)))
    scratch = Slice(ctypes.cast(memory, ctypes.c_void_p), size)
    for _ in range(2):
        result = walk(Slice.borrow(text), Slice.borrow(files), names.index(entry), scratch)
        assert memory[size] == 999
        assert result == status, (entry, status, result)
        if status:
            assert (names[memory[1]], memory[2]) == (expected, offset)
        else:
            base = 3 + 3 * len(rows)
            actual = [names[i] for i in memory[base:base + memory[0]]]
            assert actual == expected, (entry, actual, expected)
    scratch.size -= 1
    assert walk(Slice.borrow(text), Slice.borrow(files), names.index(entry), scratch) == 1


def compiler():
    names = ["paths", "modules", "scan", "directives", "ascii"]
    files = {"/" + n + ".sx": Path("compiler", n + ".sx").read_bytes() for n in names}
    trial(files, "/modules.sx", ["/ascii.sx", "/scan.sx", "/directives.sx", "/paths.sx", "/modules.sx"])
    trial(files, "/directives.sx", ["/ascii.sx", "/scan.sx", "/directives.sx"])
    trial(files, "/scan.sx", ["/ascii.sx", "/scan.sx"])


def diamond():
    files = {
        "/pkg/cold/unused.sx": b"import unknown\n",
        "/pkg/side/left.sx": b"import common\n",
        "/pkg/common.sx": b"pub dylib fn value() -> usize { 7 }\n",
        "/pkg/main.sx": b"import side.left\nimport side.right\n",
        "/pkg/side/right.sx": b"import common\n",
    }
    trial(files, "/pkg/main.sx", ["/pkg/common.sx", "/pkg/side/left.sx",
                                  "/pkg/side/right.sx", "/pkg/main.sx"])
    files["/pkg/side/common.sx"] = b""
    trial(files, "/pkg/main.sx", ["/pkg/side/common.sx", "/pkg/side/left.sx",
                                  "/pkg/side/right.sx", "/pkg/main.sx"])


def lookup():
    files = {
        "/pkg/main.sx": b"import outer.inner\n",
        "/pkg/outer/inner.sx": b"import child . leaf\n",
        "/pkg/pass/child/leaf.sx": b"",
        "/pkg/child/leaf.sx": b"",
        "/pkg/outer/child/leaf.sx": b"",
    }
    for target in ["/pkg/outer/child/leaf.sx", "/pkg/child/leaf.sx", "/pkg/pass/child/leaf.sx"]:
        trial(files, "/pkg/main.sx", [target, "/pkg/outer/inner.sx", "/pkg/main.sx"])
        del files[target]
    trial(files, "/pkg/main.sx", "/pkg/outer/inner.sx", 2)


def diagnostics():
    folder = Path(sys.argv[3])
    files = {"/main.sx": b"import branch\n", "/alpha.sx": b""}
    for target, status, law in [("lost", 2, "module.import"), ("main", 3, "module.cycle")]:
        files["/branch.sx"] = b"import alpha\nimport " + target.encode() + b"\n"
        trial(files, "/main.sx", "/branch.sx", status, 13)
        for name, source in files.items():
            (folder / name[1:]).write_bytes(source)
        seed = subprocess.run([sys.argv[1], "build", "main.sx", "--dylib", "-o", "ref.so"],
                              cwd=folder, capture_output=True, text=True, timeout=10)
        assert seed.returncode and seed.stderr.strip() == "2:1: " + law, seed.stderr
    trial({"/main.sx": b"import main"}, "/main.sx", "/main.sx", 3)
    for source, status, offset in [
        (b"\n\timport absent\n", 2, 2),
        (b"import Wrong\n", 2, 7),
        (b"import a.", 2, 8),
        (b"import a //\n", 10, 9),
        (b"dylib plugin\n", 4, 0),
        (b"dylib bad . 9\n", 5, 12),
    ]:
        trial({"/main.sx": source}, "/main.sx", "/main.sx", status, offset)


signal.alarm(30)
{"compiler": compiler, "diamond": diamond, "lookup": lookup, "diagnostics": diagnostics}[sys.argv[4]]()
"#;

fn verify(case: &str) {
    let directory = tempfile::tempdir().unwrap();
    let library = directory.path().join("modules.so");
    let seed = env!("CARGO_BIN_EXE_simplex");
    let build = Command::new(seed)
        .current_dir("../..")
        .args(["build", "compiler/modules.sx", "--dylib", "-o"])
        .arg(&library)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let trials = Command::new("python3")
        .current_dir("../..")
        .args(["-I", "-c", DRIVER, seed])
        .arg(library)
        .arg(directory.path())
        .arg(case)
        .status()
        .unwrap();
    assert!(trials.success());
}

#[test]
fn compiler() {
    verify("compiler");
}

#[test]
fn diamond() {
    verify("diamond");
}

#[test]
fn lookup() {
    verify("lookup");
}

#[test]
fn diagnostics() {
    verify("diagnostics");
}
