use simplex::{Code, Failure, check, render, scan, verify};
use std::fs;
use std::path::Path;

#[test]
fn repository() {
    let root = Path::new("../../cases");
    let report = verify(root).expect("golden suite clean");
    assert_eq!(report.domains, 9);
    assert_eq!(report.passed, 42);
    assert_eq!(report.rejected, 157);
}

#[test]
fn prologue() {
    let raw = "dylib zeta.store\nimport beta.net\nimport alpha\ndylib core.cache\nconst base = 1\n";
    let tokens = simplex::tokenize(raw).expect("tokens");
    let parsed = simplex::parser::parse(&tokens).expect("parse");
    let expected =
        "import alpha\nimport beta.net\ndylib core.cache\ndylib zeta.store\n\nconst base = 1\n";
    assert_eq!(render(&parsed), expected);
    let roundtrip = check(expected).expect("canonical prologue");
    assert_eq!(render(&roundtrip), expected);
    assert_eq!(scan(raw).unwrap_err().code, Code::Format);
    assert_eq!(scan("import span\n").expect("prologue only").len(), 3);
    assert_eq!(
        scan("fn run() -> u64 {\n    import span\n    1\n}\n")
            .unwrap_err()
            .code,
        Code::Import
    );
    assert_eq!(
        scan("fn run() -> u64 {\n    dylib codec\n    1\n}\n")
            .unwrap_err()
            .code,
        Code::Boundary
    );
}

#[test]
fn closures() {
    let looped = "\
interface Step {
    fn next(self: &Self, limit: u64) -> u64
}

fn run(step: &Step, limit: u64) -> u64 {
    step.next(limit)
}

fn climb(limit: u64) -> u64 {
    run((n) loop switch n == 0 {
        true => break 1
        false => break n + 1
    }, limit)
}
";
    check(looped).expect("loop sam");
    let reversed = "\
interface Accum {
    fn add(self: &var Self, value: u64) -> u64
}

fn run(value: u64, accum: &var Accum) -> u64 {
    accum.add(value)
}

fn broken(base: u64) -> u64 {
    let total = base
    run(total, &var (x) {
        total = total + x
        total
    })
}
";
    assert_eq!(check(reversed).unwrap_err().code, Code::Conflict);
    let stored = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

struct Boxed {
    mapper: &Mapper
}
";
    assert_eq!(check(stored).unwrap_err().code, Code::Storage);
    let empty = "\
interface Empty {
}

const broken: &Empty = () { 1 }
";
    assert_eq!(check(empty).unwrap_err().code, Code::Conformance);
}

#[test]
fn laws() {
    let sample =
        "inline route(code: u16) bucket code {\n    200 => Status.ok\n    _ => Status.fault\n}\n";
    let program = check(sample).expect("valid control sample");
    assert_eq!(render(&program), sample);
    assert!(scan("const packet = Packet { tag: 1 }\n").is_ok());
    assert!(scan("const wide = port.into<u64>()\n").is_ok());
    assert!(scan("const shifted = mask >> 2\n").is_ok());
    assert_eq!(
        scan("// forbidden\nconst answer = 1\n").unwrap_err().code,
        Code::Comment
    );
    assert_eq!(
        scan("const user_name = 1\n").unwrap_err().code,
        Code::Singleword
    );
    for (source, line, column) in [
        ("mut port = 1\n", 1, 1),
        ("var count: u64 = 0\n", 1, 1),
        ("limit: usize = 4096\n", 1, 6),
        (
            "fn listen() -> u16 {\n    port := 8080\n    port + port\n}\n",
            2,
            10,
        ),
    ] {
        let fault = scan(source).unwrap_err();
        assert_eq!(
            (fault.code, fault.line, fault.column),
            (Code::Declaration, line, column)
        );
    }
    assert_eq!(scan("count--\n").unwrap_err().code, Code::Assignment);
    assert_eq!(
        scan("const port = 8080;\n").unwrap_err().code,
        Code::Semicolon
    );
    assert_eq!(
        scan("const wide = (-42).into<i64>()\n").unwrap_err().code,
        Code::Cast
    );
    assert_eq!(
        scan("check(left<right, top>bottom)\n").unwrap_err().code,
        Code::Spacing
    );
    assert_eq!(
        scan("const sum = left\n    - right\n").unwrap_err().code,
        Code::Continuation
    );
    assert_eq!(scan("if ready {}\n").unwrap_err().code, Code::If);
    assert_eq!(scan("while ready {}\n").unwrap_err().code, Code::While);
    assert_eq!(
        scan("fn drain() -> u64 {\n    return 1\n}\n")
            .unwrap_err()
            .code,
        Code::Return
    );
    assert_eq!(
        scan("inline grade(x: i64) bucket {\n    x < 0 => Bound.low\n}\n")
            .unwrap_err()
            .code,
        Code::Bucket
    );
    assert_eq!(scan("const _ = 1\n").unwrap_err().code, Code::Discard);
    assert_eq!(
        scan("inline toggle(active: bool) switch active {\n    true => Mode.live\n    _ => Mode.idle\n}\n")
            .unwrap_err()
            .code,
        Code::Discard
    );
}

#[test]
fn unlisted() {
    let dir = tempfile::tempdir().expect("tempdir");
    for domain in [
        "async", "borrow", "comptime", "control", "dylib", "lexical", "meta", "model", "module",
    ] {
        let sub = dir.path().join(domain);
        fs::create_dir_all(sub.join("reject")).expect("mkdir");
        fs::write(sub.join("suite.toml"), format!("domain = \"{domain}\"\n")).expect("manifest");
    }
    fs::write(dir.path().join("lexical/reject/rogue.sx"), "if ready {}\n").expect("specimen");
    let error = verify(dir.path()).expect_err("unlisted must refuse");
    assert_eq!(
        error,
        Failure::Unlisted {
            domain: "lexical".into(),
            file: "rogue.sx".into(),
        }
    );
}
