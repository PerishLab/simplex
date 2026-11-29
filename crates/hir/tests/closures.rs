use simplex::Code;
use simplex_hir::{Fault, lower, translate};
use simplex_ir::{Operation, prepare, verify};
use simplex_target::{Platform, compile};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn stage(dir: &Path, name: &str, source: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, source).expect("write specimen");
    path
}

fn check(code: Code, dir: &Path, name: &str, source: &str) {
    let path = stage(dir, name, source);
    match lower("app", &path, false) {
        Err(Fault::Frontend(finding)) => assert_eq!(finding.code, code, "{name}: {finding}"),
        other => panic!("expected {code} for {name}, got {other:?}"),
    }
}

#[test]
fn sam() {
    let scratch = tempdir().expect("tempdir");
    let source = concat!(
        "Grade := enum {\n    low\n    high\n}\n\n",
        "Mapper<A, B> := interface {\n    apply: (self: &Self, item: A) -> B\n}\n\n",
        "Accum := interface {\n    add: (self: &var Self, item: u64) -> u64\n}\n\n",
        "run := (mapper: &Mapper<u64, u64>, item: u64) -> u64 {\n    mapper.apply(item)\n}\n\n",
        "classify := (grader: &Mapper<u64, Grade>, item: u64) -> u64 switch grader.apply(item) {\n    Grade.low => 1\n    Grade.high => 7\n}\n\n",
        "drive := (accum: &var Accum, item: u64) -> u64 {\n    accum.add(item)\n}\n\n",
        "invoke := (func: fn(u64) -> u64, item: u64) -> u64 {\n    func(item)\n}\n\n",
        "sync := (seed: u64) -> i64 {\n",
        "    var total: u64 = seed\n",
        "    var acc: &var Accum = (x) {\n        total += x\n        total\n    }\n",
        "    var out: u64 = invoke((x: u64) -> u64 { x + 1 }, 4)\n",
        "    out += run((x) { x + 2 }, 3)\n",
        "    out += run((x) { x + seed }, 5)\n",
        "    out += classify((x) bucket x {\n        0..5 => Grade.low\n        _ => Grade.high\n    }, 9)\n",
        "    out += run((x) switch x == 0 {\n        true => 2\n        false => 6\n    }, 9)\n",
        "    out += run((x) loop switch x == 0 {\n        true => break 3\n        false => break x - 5\n    }, 9)\n",
        "    out += drive(acc, 8)\n",
        "    (out + total).as<i64>()\n",
        "}\n\n",
        "pub main := () -> i64 {\n    sync(10)\n}\n",
    );
    let entry = stage(scratch.path(), "sam.sx", source);
    let mut module = translate("app", &entry, false).expect("translate sam");
    verify(&module).expect("verify pre-prepare");
    assert!(
        module
            .tables
            .iter()
            .any(|t| t.symbol.starts_with("sx$vt$sam$app$sam$"))
    );
    let syncfn = module
        .functions
        .iter()
        .find(|f| f.symbol == "sx$app$sam$sync")
        .expect("sync fn");
    let allocated = syncfn.blocks.iter().flat_map(|b| &b.body).any(|inst| {
        matches!(
            &inst.op,
            Operation::Call { symbol, .. } if symbol == "sx$rt$alloc"
        )
    });
    assert!(!allocated, "stack SAM must never heap-allocate");
    prepare(&mut module).expect("prepare");
    verify(&module).expect("verify prepared");
    for platform in [Platform::Linux, Platform::Windows, Platform::Apple] {
        let artifact = compile(platform, "sam", &module).expect("target compile");
        let bytes = simplex_object::emit(&artifact).expect("object emit");
        assert!(!bytes.is_empty());
    }
}

#[test]
fn coroutines() {
    let scratch = tempdir().expect("tempdir");
    let source = concat!(
        "Async := interface {\n    step: async (self: &var Self, item: u64) -> u64\n}\n\n",
        "pump := async (worker: &var Async, item: u64) -> u64 {\n",
        "    worker.step(item).await\n",
        "}\n\n",
        "pub main := async () -> i64 {\n",
        "    var total: u64 = 4\n",
        "    var worker: &var Async = async (x) {\n",
        "        yield()\n",
        "        total += x\n",
        "        total\n",
        "    }\n",
        "    var got := pump(worker, 6).await\n",
        "    (got + total).as<i64>()\n",
        "}\n",
    );
    let entry = stage(scratch.path(), "asyncsam.sx", source);
    let mut module = translate("app", &entry, false).expect("translate async sam");
    verify(&module).expect("verify async sam");
    assert!(
        module
            .functions
            .iter()
            .any(|f| f.symbol.starts_with("sx$impl$sam$app$asyncsam$") && f.asynchronous)
    );
    prepare(&mut module).expect("prepare async sam");
    verify(&module).expect("verify prepared async sam");
    for platform in [Platform::Linux, Platform::Windows, Platform::Apple] {
        let artifact = compile(platform, "asyncsam", &module).expect("compile async sam");
        let bytes = simplex_object::emit(&artifact).expect("emit async sam");
        assert!(!bytes.is_empty());
    }
}

#[test]
fn rejections() {
    let scratch = tempdir().expect("tempdir");
    stage(
        scratch.path(),
        "iface.sx",
        concat!(
            "pub Mapper := interface {\n    apply: (self: &Self, item: u64) -> u64\n}\n\n",
            "pub Accum := interface {\n    add: (self: &var Self, item: u64) -> u64\n}\n\n",
            "pub Action := interface {\n    fire: (self: &Self, item: u64)\n}\n\n",
            "pub Dual := interface {\n",
            "    first: (self: &Self, item: u64) -> u64\n",
            "    second: (self: &Self, item: u64) -> u64\n",
            "}\n\n",
            "pub Generic<A> := interface {\n    parse: (self: &Self, item: A) -> u64\n}\n\n",
            "pub map := (mapper: &Mapper, item: u64) -> u64 {\n    mapper.apply(item)\n}\n\n",
            "pub gen := (parser: &Generic<u64>, item: u64) -> u64 {\n    parser.parse(item)\n}\n\n",
            "pub dual := (pair: &Dual, item: u64) -> u64 {\n    pair.first(item)\n}\n",
        ),
    );
    check(
        Code::Conformance,
        scratch.path(),
        "nonsam.sx",
        "import iface\n\nbad: &iface.Dual = (x) { x + 1 }\n\npub main := () -> i64 {\n    0\n}\n",
    );
    check(
        Code::Mutable,
        scratch.path(),
        "readonly.sx",
        concat!(
            "import iface\n\n",
            "pub main := () -> i64 {\n",
            "    var total: u64 = 1\n",
            "    var bad: &iface.Mapper = (x) {\n        total += x\n        total\n    }\n",
            "    iface.map(bad, 3).as<i64>()\n",
            "}\n",
        ),
    );
    check(
        Code::Mutable,
        scratch.path(),
        "needmut.sx",
        "import iface\n\nbad: &iface.Accum = (x) { x + 1 }\n\npub main := () -> i64 {\n    0\n}\n",
    );
    check(
        Code::Escape,
        scratch.path(),
        "escape.sx",
        concat!(
            "import iface\n\n",
            "leak := (seed: u64) -> &iface.Mapper {\n    (x) { x + seed }\n}\n\n",
            "pub main := () -> i64 {\n    0\n}\n",
        ),
    );
    check(
        Code::Conflict,
        scratch.path(),
        "conflict.sx",
        concat!(
            "import iface\n\n",
            "step := (acc: &var iface.Accum, v: u64) -> u64 {\n    acc.add(v)\n}\n\n",
            "pub main := () -> i64 {\n",
            "    var total: u64 = 1\n",
            "    var acc: &var iface.Accum = (x) {\n        total += x\n        total\n    }\n",
            "    total += 2\n",
            "    (step(acc, 3) + 0).as<i64>()\n",
            "}\n",
        ),
    );
    check(
        Code::Storage,
        scratch.path(),
        "storage.sx",
        "import iface\n\nBad := struct {\n    slot: &iface.Mapper\n}\n\npub main := () -> i64 {\n    0\n}\n",
    );
    check(
        Code::Coercion,
        scratch.path(),
        "badparam.sx",
        concat!(
            "import iface\n\n",
            "pub main := () -> i64 {\n",
            "    (iface.map((x: bool) -> u64 {\n",
            "        switch x {\n            true => 3\n            false => 4\n        }\n",
            "    }, 3) + 0).as<i64>()\n",
            "}\n",
        ),
    );
    check(
        Code::Coercion,
        scratch.path(),
        "badsize.sx",
        "import iface\n\npub main := () -> i64 {\n    (iface.map((x: usize) -> u64 { x.into<u64>() }, 3) + 0).as<i64>()\n}\n",
    );
    check(
        Code::Coercion,
        scratch.path(),
        "badret.sx",
        "import iface\n\npub main := () -> i64 {\n    (iface.map((x: u64) -> bool { x == 0 }, 3) + 0).as<i64>()\n}\n",
    );
    check(
        Code::Coercion,
        scratch.path(),
        "badbody.sx",
        "import iface\n\npub main := () -> i64 {\n    (iface.map((x: u64) { x == 0 }, 3) + 0).as<i64>()\n}\n",
    );
    check(
        Code::Coercion,
        scratch.path(),
        "badswitch.sx",
        concat!(
            "import iface\n\n",
            "pub main := () -> i64 {\n",
            "    var bad: &iface.Mapper = (x) switch x == 0 {\n        true => false\n        false => true\n    }\n",
            "    (iface.map(bad, 3) + 0).as<i64>()\n",
            "}\n",
        ),
    );
    check(
        Code::Conformance,
        scratch.path(),
        "voidret.sx",
        "import iface\n\nbad: &iface.Action = (x: u64) -> u64 { x }\n\npub main := () -> i64 {\n    0\n}\n",
    );
    check(
        Code::Coercion,
        scratch.path(),
        "localgen.sx",
        concat!(
            "Generic<A> := interface {\n    parse: (self: &Self, item: A) -> u64\n}\n\n",
            "gen := (parser: &Generic<u64>, item: u64) -> u64 {\n    parser.parse(item)\n}\n\n",
            "pub main := () -> i64 {\n    (gen((x: usize) -> u64 { x.into<u64>() }, 3) + 0).as<i64>()\n}\n",
        ),
    );
    check(
        Code::Coercion,
        scratch.path(),
        "impgen.sx",
        "import iface\n\npub main := () -> i64 {\n    (iface.gen((x: usize) -> u64 { x.into<u64>() }, 3) + 0).as<i64>()\n}\n",
    );
}
