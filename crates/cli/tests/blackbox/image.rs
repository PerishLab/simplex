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
import sys
from pathlib import Path

Word = c.c_size_t

class File(c.Structure):
    _fields_ = [(name, Word) for name in ("path", "start", "source", "end")]

class Slice(c.Structure):
    _fields_ = [("address", c.c_void_p), ("size", Word)]
    @classmethod
    def borrow(cls, array):
        return cls(c.cast(array, c.c_void_p), len(array))

lib = c.CDLL(str(Path(sys.argv[1]).resolve()))
try:
    image = getattr(lib, "sx$app$compile$image")
except AttributeError:
    sys.exit(3)
image.argtypes = [Slice, Slice, Slice, Slice]
image.restype = Word
out = Path(sys.argv[2])
rows = []
data = bytearray()
for name in sys.argv[3:]:
    raw = Path(name).read_bytes()
    path = b"/" + Path(name).name.encode()
    mark = len(data)
    data.extend(path)
    start = len(data)
    data.extend(raw)
    rows.append(File(mark, start, start, len(data)))
files = (File * len(rows))(*rows)
text = (c.c_ubyte * len(data)).from_buffer(data)

def generate(nwords, nbytes, fill=0xA5):
    words = (c.c_uint64 * (nwords + 1))()
    blob = (c.c_ubyte * (nbytes + 1))()
    c.memset(words, fill, c.sizeof(words))
    c.memset(blob, fill, c.sizeof(blob))
    count = image(Slice.borrow(text), Slice.borrow(files),
                  Slice(c.addressof(words), nwords), Slice(c.addressof(blob), nbytes))
    marker = int.from_bytes(bytes([fill]) * 8, "little")
    assert words[nwords] == marker and count <= nbytes
    assert bytes(blob)[count:] == bytes([fill]) * (nbytes + 1 - count)
    if count == 0:
        assert all(word == marker for word in words)
    return list(words), bytes(blob[:count])

for nwords, nbytes in ((8192, 1 << 20), (65536, 1 << 22)):
    first, payload = generate(nwords, nbytes)
    if not payload:
        continue
    assert not payload.startswith(b"\x7fELF")
    second, replay = generate(nwords, nbytes, 0x5A)
    assert replay == payload
    # The first untouched word differs even when the IR ends in a sentinel value.
    used = next(i for i, pair in enumerate(zip(first, second)) if pair[0] != pair[1])
    assert used > 0
    assert all(word == first[-1] for word in first[used:])
    assert all(word == second[-1] for word in second[used:])
    exact, artifact = generate(used, len(payload))
    assert exact[:used] == first[:used] and artifact == payload
    assert not generate(used - 1, len(payload))[1]
    assert not generate(used, len(payload) - 1)[1]
    out.write_bytes(artifact)
    raise SystemExit(0)
sys.exit(2)
"#;

const EXEC: &str = r#"
import ctypes as c
import mmap
import sys
from pathlib import Path

class Span(c.Structure):
    _fields_ = [("kind", c.c_size_t), ("end", c.c_size_t)]

blob = Path(sys.argv[1]).read_bytes()
need = max(len(blob), 4096)
need = (need + 4095) & ~4095
memory = mmap.mmap(-1, need, prot=mmap.PROT_READ | mmap.PROT_WRITE | mmap.PROT_EXEC)
memory.write(blob)
scan = c.CFUNCTYPE(Span, c.c_void_p, c.c_size_t, c.c_size_t, c.c_bool)(
    c.addressof(c.c_char.from_buffer(memory))
)
for path in sys.argv[2:]:
    source = Path(path).read_bytes()
    size = len(source)
    buffer = c.create_string_buffer(source + b'z"')
    offset = 0
    spaced = True
    while True:
        span = scan(buffer, size, offset, spaced)
        if span.kind == 0:
            assert span.end == offset == size, (offset, span.end, size)
            break
        assert offset < span.end <= size, (span.kind, offset, span.end, size)
        print(span.kind, span.end, int(spaced))
        if span.kind >= 8:
            break
        spaced = span.kind in (1, 2)
        offset = span.end
    assert buffer.raw == source + b'z"\0'
    print("done")
"#;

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
        Command::new("python3")
            .args(["-I", "-c", GENERATE])
            .arg(self.home.path().join("compile.so"))
            .arg(blob)
            .args(files)
            .output()
            .unwrap()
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
                String::from_utf8_lossy(&result.stderr)
            ),
            code => panic!(
                "generate exited {code:?}\n{}",
                String::from_utf8_lossy(&result.stderr)
            ),
        }
    }
}

impl Shot {
    fn execute(&self, files: &[PathBuf]) -> String {
        let result = Command::new("python3")
            .args(["-I", "-c", EXEC])
            .arg(&self.blob)
            .args(files)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "exec exited {}\n{}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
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
