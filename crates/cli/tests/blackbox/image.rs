#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use super::corpus;
use super::scanner;
use simplex::tokenize;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GENERATE: &str = r#"
import ctypes as c
import hashlib
import mmap
import os
import signal
import sys
from pathlib import Path

Word = c.c_size_t

class File(c.Structure):
    _fields_ = [(name, Word) for name in ("path", "start", "source", "end")]

class Slice(c.Structure):
    _fields_ = [("address", c.c_void_p), ("size", Word)]
    @classmethod
    def borrow(cls, array):
        return cls(c.addressof(array), len(array))

def load(path, image, symbol):
    abi = c.CFUNCTYPE(Word, Slice, Slice, Slice, Slice)
    if path.suffix == ".so":
        library = c.CDLL(str(path))
        try:
            return abi((symbol, library)), library
        except AttributeError:
            sys.exit(3)
    memory = mmap.mmap(-1, len(image), prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
    memory.write(image)
    return abi(c.addressof(c.c_char.from_buffer(memory))), memory

def pack(root, paths):
    rows = []
    data = bytearray()
    names = []
    for path in paths:
        name = "/" + path.relative_to(root).as_posix()
        names.append(name)
        mark = len(data)
        data.extend(name.encode())
        start = len(data)
        data.extend(path.read_bytes())
        rows.append(File(mark, start, start, len(data)))
    return (c.c_ubyte * len(data)).from_buffer(data), (File * len(rows))(*rows), names

def generate(image, text, files, nwords, nbytes, fill):
    words = (c.c_uint64 * (nwords + 2))()
    blob = (c.c_ubyte * (nbytes + 2))()
    c.memset(words, fill, c.sizeof(words))
    c.memset(blob, fill, c.sizeof(blob))
    count = image(Slice.borrow(text), Slice.borrow(files),
                  Slice(c.addressof(words) + 8, nwords), Slice(c.addressof(blob) + 1, nbytes))
    marker = int.from_bytes(bytes([fill]) * 8, "little")
    assert words[0] == words[-1] == marker and count <= nbytes
    raw = bytes(blob)
    assert raw[0] == fill and raw[1 + count:] == bytes([fill]) * (nbytes + 1 - count)
    ir = bytes(words)[8:-8]
    if count == 0:
        assert ir == bytes([fill]) * len(ir)
    return ir, raw[1:1 + count]

def verify(image, text, files):
    nwords, nbytes = 262144, 4 << 20
    ir, payload = generate(image, text, files, nwords, nbytes, 0xA5)
    if not payload:
        return b"", b""
    assert not payload.startswith(b"\x7fELF")
    replay, repeated = generate(image, text, files, nwords, nbytes, 0x5A)
    assert repeated == payload
    end = next((i for i in range(0, len(ir), 8) if ir[i:i + 8] != replay[i:i + 8]), len(ir))
    assert end > 0
    assert ir[end:] == b"\xa5" * (len(ir) - end)
    assert replay[end:] == b"\x5a" * (len(ir) - end)
    exact, artifact = generate(image, text, files, end // 8, len(payload), 0xA5)
    assert exact == ir[:end] and artifact == payload
    assert not generate(image, text, files, end // 8 - 1, len(payload), 0xA5)[1]
    assert not generate(image, text, files, end // 8, len(payload) - 1, 0xA5)[1]
    return exact, artifact

signal.alarm(60)
producer, symbol, root, out, *paths = sys.argv[1:]
producer, out = Path(producer).resolve(), Path(out)
binary = producer.read_bytes()
text, files, names = pack(Path(root), map(Path, paths))
data, table = bytes(text), bytes(files)
digest = hashlib.sha256
print(f"pid={os.getpid()} producer={producer.name} sha256={digest(binary).hexdigest()} "
      f"entry={symbol if producer.suffix == '.so' else '0'} target=linux-x86_64 "
      f"input_bytes={len(data)} input_sha256={digest(data + table).hexdigest()} "
      f"files={','.join(names)}", flush=True)
image, owner = load(producer, binary, symbol)
ir, artifact = verify(image, text, files)
assert bytes(text) == data and bytes(files) == table
if not artifact:
    print("refused with both output buffers intact", flush=True)
    sys.exit(2)
out.write_bytes(artifact)
print(f"output={out.name} bytes={len(artifact)} sha256={digest(artifact).hexdigest()} "
      f"words={len(ir) // 8} ir_sha256={digest(ir).hexdigest()}")

"#;

pub(super) struct Producer<'a> {
    pub(super) path: &'a Path,
    pub(super) symbol: &'a str,
}

impl Producer<'_> {
    pub(super) fn run(&self, root: &Path, blob: &Path, files: &[impl AsRef<OsStr>]) -> Output {
        Command::new("python3")
            .env_clear()
            .args(["-I", "-c", GENERATE])
            .arg(self.path)
            .arg(self.symbol)
            .arg(root)
            .arg(blob)
            .args(files)
            .output()
            .unwrap()
    }
}

pub(super) struct Tool {
    home: tempfile::TempDir,
}

struct Shot {
    home: tempfile::TempDir,
    blob: PathBuf,
}

impl Tool {
    pub(super) fn open() -> Self {
        let home = tempfile::tempdir().unwrap();
        let compiler = home.path().join("compile.so");
        let built = Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir("../..")
            .args(["build", "compiler/compile.sx", "--dylib", "-o"])
            .arg(&compiler)
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        Self { home }
    }

    pub(super) fn generate(&self, blob: &Path, files: &[impl AsRef<OsStr>]) -> Output {
        Producer {
            path: &self.home.path().join("compile.so"),
            symbol: "sx$app$compile$image",
        }
        .run(Path::new(files[0].as_ref()).parent().unwrap(), blob, files)
    }

    fn incomplete(&self) {
        let src = self.home.path().join("partial.sx");
        let blob = self.home.path().join("partial.bin");
        for arms in ["true => 11", "true => 11\n        true => 19"] {
            let source = format!(
                "pub dylib fn probe(x: bool) -> usize {{\n    switch x {{\n        {arms}\n    }}\n}}\n"
            );
            fs::write(&src, source).unwrap();
            let result = self.generate(&blob, &[&src]);
            assert_eq!(result.status.code(), Some(2), "{result:?}");
            assert!(!blob.exists());
        }
    }

    fn emit(&self, ascii: Option<&str>) -> Shot {
        let home = tempfile::tempdir().unwrap();
        let root = Path::new("../..");
        let scan = home.path().join("scan.sx");
        let module = home.path().join("ascii.sx");
        fs::copy(root.join("compiler/scan.sx"), &scan).unwrap();
        match ascii {
            None => {
                fs::copy(root.join("compiler/ascii.sx"), &module).unwrap();
            }
            Some(text) => fs::write(&module, text).unwrap(),
        }
        let blob = home.path().join("scan.bin");
        let result = self.generate(&blob, &[&scan, &module]);
        match result.status.code() {
            Some(3) => panic!("compiler does not export sx$app$compile$image"),
            Some(0) => {
                assert!(blob.is_file());
                Shot { home, blob }
            }
            Some(2) => panic!(
                "image refused dual-module scan\n{}",
                String::from_utf8_lossy(&result.stdout)
            ),
            code => panic!(
                "generate exited {code:?}\n{}{}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            ),
        }
    }
}

impl Shot {
    fn execute(&self, files: &[PathBuf]) -> String {
        scanner::scan(&self.blob, files)
    }

    fn scan(&self, source: &str) -> Result<Vec<simplex::Token>, (simplex::Finding, usize)> {
        let input = self.home.path().join("input.sx");
        fs::write(&input, source).unwrap();
        let batch = self.execute(&[input]);
        scanner::tokens(source, batch.strip_suffix("done\n").unwrap())
    }

    fn rows(&self, source: &str) -> Vec<(usize, usize, usize)> {
        let input = self.home.path().join("probe.sx");
        fs::write(&input, source).unwrap();
        self.execute(&[input])
            .strip_suffix("done\n")
            .unwrap()
            .lines()
            .map(|record| {
                let fields: Vec<usize> = record
                    .split_whitespace()
                    .map(|field| field.parse().unwrap())
                    .collect();
                let &[kind, end, spaced] = fields.as_slice() else {
                    panic!("invalid scanner record {record}");
                };
                (kind, end, spaced)
            })
            .collect()
    }
}

fn specimens(shot: &Shot) {
    let cases = corpus::suite();
    let files = cases.keys().cloned().collect::<Vec<_>>();
    let seed = tempfile::tempdir().unwrap();
    scanner::build(seed.path());
    let baseline = scanner::records(seed.path(), &files);
    let batch = shot.execute(&files);
    let mut expected = baseline.split_terminator("done\n");
    let mut records = batch.split_terminator("done\n");
    for (path, code) in cases {
        let source = fs::read_to_string(&path).unwrap();
        let actual = records.next().unwrap();
        assert_eq!(actual, expected.next().unwrap(), "kind/end {path:?}");
        let native = scanner::tokens(&source, actual).map_err(|(finding, _)| finding);
        if let Err(finding) = &native {
            assert_eq!(Some(finding.code), code, "manifest for {path:?}");
        }
        assert_eq!(native, tokenize(&source), "{path:?}");
    }
    assert!(records.next().is_none());
    assert!(expected.next().is_none());
}

#[test]
fn image() {
    let tool = Tool::open();
    let original = tool.emit(None);
    assert!(original.rows("").is_empty());
    assert_eq!(original.rows("\"\\q\""), [(9, 2, 1)]);
    assert_eq!(original.rows("\"\\n\""), [(6, 4, 1)]);
    assert_eq!(original.rows(" \"\\q\""), [(1, 1, 1), (9, 3, 1)]);
    assert_eq!(original.rows("\"\\q\"x"), [(9, 2, 1)]);
    specimens(&original);

    let ascii = fs::read_to_string("../../compiler/ascii.sx").unwrap();
    let next = ascii.replacen("value == 'n'", "value == 'q'", 1);
    assert_ne!(next, ascii);
    let swapped = tool.emit(Some(&next));
    assert_eq!(swapped.rows("\"\\q\""), [(6, 4, 1)]);
    assert_eq!(swapped.rows("\"\\n\""), [(9, 2, 1)]);
    assert!(original.scan("\"\\q\"").is_err());
    assert!(swapped.scan("\"\\q\"").is_ok());
    assert!(tokenize("\"\\q\"").is_err());
    assert_eq!(
        fs::read(swapped.home.path().join("scan.sx")).unwrap(),
        fs::read("../../compiler/scan.sx").unwrap()
    );
    tool.incomplete();
}
