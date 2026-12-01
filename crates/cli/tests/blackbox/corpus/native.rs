use super::Stage;
use crate::{frontend, scanner};
use simplex::{Code, Finding};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MODULES: &[&str] = &[
    "front/surface.sx",
    "front/frame.sx",
    "cursor.sx",
    "ir.sx",
    "scan.sx",
    "ascii.sx",
];

const WRAPPER: &str = r#"import front.frame
import front.surface

pub dylib fn run(source: &[u8], marks: &[u64], mem: &var [u64]) -> u64 {
    const count = (marks.len() - 1) / 3
    mem[frame.tokens] = count.as<u64>()
    for index in 1..marks.len() { mem[frame.header + index - 1] = marks[index] }
    switch surface.audit(
        source,
        &var mem[0..mem.len()],
        surface.Band { source: marks[0].as<usize>(), end: source.len(), from: 1, to: count, index: 2 },
    ) {
        true => 0
        false => switch mem[frame.notice] / 256 == 2 {
            true => mem[frame.locus] * 256 + mem[frame.notice] % 256
            false => 255
        }
    }
}
"#;

const DRIVER: &str = r#"
import ctypes as c
import signal
import sys
from pathlib import Path

signal.alarm(30)
library = c.CDLL(sys.argv[1])
call = getattr(library, "sx$app$trial$run")
word = c.c_size_t
call.argtypes = [c.c_void_p, word] * 3
call.restype = c.c_uint64

def audit(source, trace):
    prefix = b"prior\n"
    origin = len(prefix)
    offset = 0
    marks = [origin, 0, origin - 1, 3]
    for row in trace.splitlines():
        kind, end, _ = map(int, row.split())
        if kind >= 8:
            return ("scan", kind, offset)
        if kind >= 3:
            marks.extend([origin + offset, origin + end, kind])
        offset = end
    assert offset == len(source)
    packed = prefix + source
    data = c.create_string_buffer(packed + b"z")
    spans = (c.c_uint64 * len(marks))(*marks)
    scratch = (c.c_uint64 * (32 + len(marks)))()
    result = call(data, len(packed), spans, len(spans), scratch, len(scratch))
    assert data.raw == packed + b"z\0"
    assert list(spans) == marks
    return ("surface", result % 256, result // 256)

trace = Path(sys.argv[2]).read_text().split("done\n")
assert trace.pop() == ""
for path, record in zip(sys.argv[3:], trace, strict=True):
    print(*audit(Path(path).read_bytes(), record), flush=True)
"#;

pub(super) fn records(root: &Path, files: &[PathBuf]) -> String {
    scanner::build(root);
    let trace = root.join("scan.txt");
    fs::write(&trace, scanner::records(root, files)).unwrap();

    let library = root.join("surface.so");
    frontend::Fixture::stage(root, WRAPPER, MODULES).seed(&library);
    let result = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(library)
        .arg(trace)
        .args(files)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "surface trial exited {} at {:?}\n{}",
        result.status,
        files.get(String::from_utf8_lossy(&result.stdout).lines().count()),
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

fn rule(tag: usize) -> Code {
    match tag {
        24 => Code::Cast,
        25 => Code::Spacing,
        26 => Code::Continuation,
        _ => scanner::kind(tag).unwrap_err(),
    }
}

pub(super) fn stage(source: &str, record: &str) -> Stage {
    let fields = record.split_whitespace().collect::<Vec<_>>();
    let &[layer, tag, offset] = fields.as_slice() else {
        panic!("invalid native record {record:?}");
    };
    let tag = tag.parse::<usize>().unwrap();
    let offset = offset.parse::<usize>().unwrap();
    if tag == 0 {
        assert_eq!((layer, offset), ("surface", 0));
        return Stage::Clean;
    }
    let (line, column) = position(source, offset);
    let finding = Finding {
        code: rule(tag),
        line,
        column,
    };
    match layer {
        "scan" => Stage::Scan(finding),
        "surface" => Stage::Surface(finding),
        _ => panic!("unknown native layer {record:?}"),
    }
}

pub(super) fn position(source: &str, offset: usize) -> (usize, usize) {
    let before = &source.as_bytes()[..offset];
    let line = before.split(|&byte| byte == b'\n').count();
    let column = before.rsplit(|&byte| byte == b'\n').next().unwrap().len() + 1;
    (line, column)
}
