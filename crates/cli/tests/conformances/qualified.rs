use crate::{Sandbox, contains, execute};
use std::fs;

const PARSER: &str = "\
pub interface Parser {
    fn parse(self: &Self, x: u64) -> u64
}
pub fn run(parser: &Parser, x: u64) -> u64 {
    parser.parse(x)
}
";

fn dualcodec(left: u64, right: u64) -> String {
    format!(
        "\
import alpha
import beta

fn left() -> u64 {{
    {left}
}}
fn right() -> u64 {{
    {right}
}}
pub dylib struct Decoder {{
    pub seed: u64
}}
Decoder : alpha.Parser {{
    fn parse(self: &Decoder, x: u64) -> u64 {{
        self.seed + x + left()
    }}
}}
Decoder : beta.Parser {{
    fn parse(self: &Decoder, x: u64) -> u64 {{
        self.seed + x + right()
    }}
}}
"
    )
}

const FIRST: &str = "\
import alpha

pub fn invoke(parser: &alpha.Parser, x: u64) -> u64 {
    parser.parse(x)
}
";

const SECOND: &str = "\
import beta

pub fn invoke(parser: &beta.Parser, x: u64) -> u64 {
    parser.parse(x)
}
";

const CALLER: &str = "\
import first
import second
dylib codec

pub fn main() -> i64 {
    const decoder = codec.Decoder { seed: 10 }
    (first.invoke(&decoder, 2) + second.invoke(&decoder, 2)).as<i64>()
}
";

#[test]
fn disambiguated() {
    let sandbox = Sandbox::open();
    sandbox.stage("alpha.sx", PARSER);
    sandbox.stage("beta.sx", PARSER);
    sandbox.stage("first.sx", FIRST);
    sandbox.stage("second.sx", SECOND);
    let libsrc = sandbox.stage("codec.sx", &dualcodec(1, 2));
    let mainsrc = sandbox.stage("main.sx", CALLER);
    let shared = sandbox.join("codec.so");
    let binary = sandbox.join("main");
    sandbox.build(None, &libsrc, &shared, true);
    sandbox.build(None, &mainsrc, &binary, false);
    let snap = fs::read(&binary).expect("main bytes");
    assert_eq!(execute(&binary, sandbox.root()).status.code(), Some(27));

    sandbox.stage("codec.sx", &dualcodec(10, 20));
    sandbox.build(None, &libsrc, &shared, true);
    assert_eq!(fs::read(&binary).expect("unchanged main"), snap);
    assert_eq!(execute(&binary, sandbox.root()).status.code(), Some(54));

    let (dll, exe) = (sandbox.join("win/codec.dll"), sandbox.join("win/main.exe"));
    sandbox.build(Some("windows-x86_64"), &libsrc, &dll, true);
    sandbox.build(Some("windows-x86_64"), &mainsrc, &exe, false);
    let dllbytes = fs::read(&dll).expect("dll");
    assert!(contains(
        &dllbytes,
        b"sx$impl$app$codec$Decoder$app$alpha$Parser$parse"
    ));
    assert!(contains(
        &dllbytes,
        b"sx$impl$app$codec$Decoder$app$beta$Parser$parse"
    ));

    let (dylib, mach) = (sandbox.join("mac/codec.dylib"), sandbox.join("mac/main"));
    sandbox.build(Some("darwin-aarch64"), &libsrc, &dylib, true);
    sandbox.build(Some("darwin-aarch64"), &mainsrc, &mach, false);
    let machbytes = fs::read(&dylib).expect("dylib");
    assert!(contains(
        &machbytes,
        b"_sx$impl$app$codec$Decoder$app$alpha$Parser$parse"
    ));
    assert!(contains(
        &machbytes,
        b"_sx$impl$app$codec$Decoder$app$beta$Parser$parse"
    ));
}

#[test]
fn additive() {
    let sandbox = Sandbox::open();
    sandbox.stage("alpha.sx", PARSER);
    sandbox.stage("beta.sx", PARSER);
    let single = concat!(
        "import alpha\nimport beta\n\n",
        "fn unused(p: &beta.Parser, x: u64) -> u64 {\n    p.parse(x)\n}\n",
        "pub dylib struct Decoder {\n    pub seed: u64\n}\n",
        "Decoder : alpha.Parser {\n    fn parse(self: &Decoder, x: u64) -> u64 {\n        self.seed + x + 11\n    }\n}\n",
    );
    let client = concat!(
        "import alpha\ndylib codec\n\n",
        "pub fn main() -> i64 {\n",
        "    const decoder = codec.Decoder { seed: 10 }\n",
        "    (alpha.run(&decoder, 2) + decoder.seed - decoder.seed).as<i64>()\n",
        "}\n",
    );
    let libsrc = sandbox.stage("codec.sx", single);
    let appsrc = sandbox.stage("client.sx", client);
    let shared = sandbox.join("codec.so");
    let binary = sandbox.join("client");
    sandbox.build(None, &libsrc, &shared, true);
    sandbox.build(None, &appsrc, &binary, false);
    let snap = fs::read(&binary).expect("client bytes");
    assert_eq!(execute(&binary, sandbox.root()).status.code(), Some(23));

    sandbox.stage("codec.sx", &dualcodec(11, 22));
    sandbox.build(None, &libsrc, &shared, true);
    assert_eq!(fs::read(&binary).expect("unchanged client"), snap);
    assert_eq!(execute(&binary, sandbox.root()).status.code(), Some(23));
}

#[test]
fn importedcoercion() {
    let sandbox = Sandbox::open();
    sandbox.stage("alpha.sx", PARSER);
    let bad = sandbox.write(
        "bad.sx",
        concat!(
            "import alpha\n\n",
            "pub fn main() -> i64 {\n",
            "    (alpha.run((x: bool) -> u64 {\n",
            "        switch x {\n            true => 3\n            false => 4\n        }\n",
            "    }, 2) + 0).as<i64>()\n",
            "}\n",
        ),
    );
    let out = sandbox.attempt(None, &bad, &sandbox.join("bad"), false);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("model.coercion"));

    sandbox.stage(
        "gen.sx",
        concat!(
            "pub interface Parser<A> {\n    fn parse(self: &Self, x: A) -> u64\n}\n",
            "pub fn run(parser: &Parser<u64>, x: u64) -> u64 {\n    parser.parse(x)\n}\n",
        ),
    );
    let localgen = sandbox.write(
        "localgen.sx",
        concat!(
            "interface Parser<A> {\n    fn parse(self: &Self, x: A) -> u64\n}\n",
            "fn run(parser: &Parser<u64>, x: u64) -> u64 {\n    parser.parse(x)\n}\n",
            "pub fn main() -> i64 {\n    (run((x: usize) -> u64 { x.into<u64>() }, 2) + 0).as<i64>()\n}\n",
        ),
    );
    let impgen = sandbox.write(
        "impgen.sx",
        concat!(
            "import gen\n\n",
            "pub fn main() -> i64 {\n    (gen.run((x: usize) -> u64 { x.into<u64>() }, 2) + 0).as<i64>()\n}\n",
        ),
    );
    for (src, name) in [(&localgen, "localgen"), (&impgen, "impgen")] {
        let res = sandbox.attempt(None, src, &sandbox.join(name), false);
        assert!(!res.status.success());
        assert!(String::from_utf8_lossy(&res.stderr).contains("model.coercion"));
    }
}

#[test]
fn rejections() {
    let sandbox = Sandbox::open();
    sandbox.write(
        "clash.sx",
        concat!(
            "pub interface Alpha {\n    fn score(self: &Self) -> u64\n}\n",
            "pub interface Beta {\n    fn score(self: &Self) -> u64\n}\n",
            "pub dylib struct Item {\n    pub code: u64\n}\n",
            "Item : Alpha {\n    fn score(self: &Item) -> u64 {\n        self.code\n    }\n}\n",
            "Item : Beta {\n    fn score(self: &Item) -> u64 {\n        self.code\n    }\n}\n",
        ),
    );
    let amb = sandbox.write(
        "amb.sx",
        "dylib clash\n\npub fn main() -> i64 {\n    const item = clash.Item { code: 1 }\n    (item.score() + item.code).as<i64>()\n}\n",
    );
    let out = sandbox.attempt(None, &amb, &sandbox.join("amb"), false);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("model.conformance"));

    let esc = sandbox.write(
        "esc.sx",
        "interface Mapper {\n    fn apply(self: &Self, v: u64) -> u64\n}\nfn leak(seed: u64) -> &Mapper {\n    (x) { x + seed }\n}\npub fn main() -> i64 {\n    0\n}\n",
    );
    let escout = sandbox.attempt(None, &esc, &sandbox.join("esc"), false);
    assert!(!escout.status.success());
    assert!(String::from_utf8_lossy(&escout.stderr).contains("borrow.escape"));
}
