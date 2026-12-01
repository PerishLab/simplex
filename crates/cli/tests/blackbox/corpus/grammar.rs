use super::{Stage, native, suite};
use crate::frontend::Fixture;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROBE: &str = "const value = \"λ\" ? 1 : 0\n";

const WRAPPER: &str = r#"import front.input
import rules

fn inspect(source: &[u8], result: &var [usize], spelling: &var [u8], start: usize) -> usize {
    const found = input.diagnose(source, start, source.len())
    result[0] = found.kind
    result[1] = found.at
    result[2] = switch found.stage > 0 && found.stage < 255 {
        true => rules.spell(found.kind, &var spelling[0..spelling.len()], 0)
        false => 0
    }
    found.stage
}

pub dylib fn run(source: &[u8], result: &var [usize], spelling: &var [u8]) -> usize {
    inspect(source, result, spelling, 0)
}

pub dylib fn window(source: &[u8], result: &var [usize], spelling: &var [u8]) -> usize {
    inspect(source, result, spelling, 6)
}
"#;

const DRIVER: &str = r#"
import ctypes as c
import signal
import sys
from pathlib import Path

signal.alarm(45)
library = c.CDLL(sys.argv[1])

def entry(name):
    call = getattr(library, "sx$app$trial$" + name)
    call.argtypes = [c.c_void_p, c.c_size_t] * 3
    call.restype = c.c_size_t
    return call

def inspect(call, source):
    data = c.create_string_buffer(source)
    result = (c.c_size_t * 3)()
    spelling = (c.c_ubyte * 64)()
    stage = call(data, len(source), result, len(result), spelling, len(spelling))
    kind, at, length = result
    assert data.raw == source + b"\0"
    assert length <= len(spelling)
    return stage, kind, at, length, bytes(spelling[:length]).decode("ascii")

run, window = entry("run"), entry("window")
for name in sys.argv[3:]:
    print(*inspect(run, Path(name).read_bytes()), flush=True)
source = Path(sys.argv[2]).read_bytes()
direct = inspect(run, source)
shifted = inspect(window, b"//bad\n" + source)
print(*direct, flush=True)
print(*shifted, flush=True)
"#;

fn records(root: &Path, files: &[PathBuf]) -> String {
    let library = root.join("grammar.so");
    let probe = root.join("offset.sx");
    Fixture::tree(root, WRAPPER).seed(&library);
    fs::write(&probe, PROBE).unwrap();
    let result = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(library)
        .arg(probe)
        .args(files)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "grammar probe exited {} at {:?}\n{}",
        result.status,
        files.get(String::from_utf8_lossy(&result.stdout).lines().count()),
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

fn label(source: &str, record: &str) -> Result<String, &'static str> {
    let fields = record.splitn(5, ' ').collect::<Vec<_>>();
    match fields.as_slice() {
        ["0", "0", "0", "0", ""] => Ok("clean".into()),
        [stage, kind, offset, length, rule] => {
            let name = match *stage {
                "1" => "scan",
                "2" => "surface",
                "3" => "parse",
                "4" => "control",
                _ => return Err("invalid native stage"),
            };
            if kind.parse::<usize>().unwrap_or_default() == 0 {
                return Err("invalid native rule number");
            }
            if rule.is_empty() || length.parse::<usize>() != Ok(rule.len()) {
                return Err("invalid native rule spelling");
            }
            let offset = offset
                .parse::<usize>()
                .ok()
                .filter(|&offset| offset <= source.len())
                .ok_or("invalid native offset")?;
            let (line, column) = native::position(source, offset);
            Ok(format!("{name} {line}:{column}: {rule}"))
        }
        _ => Err("invalid native finding"),
    }
}

#[test]
fn specimens() {
    let root = tempfile::tempdir().unwrap();
    let cases = suite();
    let paths = cases.keys().cloned().collect::<Vec<_>>();
    let batch = records(root.path(), &paths);
    let mut rows = batch.lines();
    let mut counts = [0; 5];
    let mut differences = Vec::new();
    for (path, expected) in cases {
        let source = fs::read_to_string(&path).unwrap();
        let seed = Stage::seed(&source);
        seed.count(&mut counts, &path, expected);
        let row = rows.next().unwrap();
        let actual = label(&source, row);
        let expected = seed.label();
        if actual.as_deref() != Ok(&expected) {
            differences.push(format!(
                "{path:?} expected {expected}, got {actual:?} from {row:?}"
            ));
        }
    }
    assert_eq!(counts, [27, 10, 31, 5, 126]);
    let direct = rows.next().unwrap();
    let shifted = rows.next().unwrap();
    if direct != shifted {
        differences.push(format!("zero start {direct:?}, shifted start {shifted:?}"));
    }
    let expected = Stage::seed(PROBE).label();
    let actual = label(PROBE, direct);
    if actual.as_deref() != Ok(&expected) {
        differences.push(format!(
            "window probe expected {expected}, got {actual:?} from {direct:?}"
        ));
    }
    assert!(rows.next().is_none());
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
