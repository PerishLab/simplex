mod filled;
mod qualified;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(crate) struct Sandbox(tempfile::TempDir);

impl Sandbox {
    pub(crate) fn open() -> Self {
        Self(tempfile::tempdir().expect("tempdir"))
    }

    pub(crate) fn root(&self) -> &Path {
        self.0.path()
    }

    pub(crate) fn join(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub(crate) fn stage(&self, name: &str, source: &str) -> PathBuf {
        let target = self.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        fs::write(&target, source).expect("write source");
        if let Err(finding) = simplex::inspect(Some(name), Some(self.root()), source) {
            panic!("invalid specimen {name}: {finding}");
        }
        target
    }

    pub(crate) fn write(&self, name: &str, source: &str) -> PathBuf {
        let target = self.join(name);
        fs::write(&target, source).expect("write raw");
        target
    }

    pub(crate) fn build(&self, target: Option<&str>, entry: &Path, output: &Path, shared: bool) {
        let result = self.attempt(target, entry, output, shared);
        let detail = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "build failed: {detail}");
    }

    pub(crate) fn attempt(
        &self,
        target: Option<&str>,
        entry: &Path,
        output: &Path,
        shared: bool,
    ) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
        command.current_dir(self.root());
        command.arg("build").arg(entry);
        if let Some(name) = target {
            command.arg("--target").arg(name);
        }
        if shared {
            command.arg("--dylib");
        }
        command.arg("-o").arg(output);
        command.output().expect("spawn simplex")
    }
}

pub(crate) fn execute(binary: &Path, directory: &Path) -> Output {
    Command::new(binary)
        .env("LD_LIBRARY_PATH", directory)
        .output()
        .expect("execute binary")
}

pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|part| part == needle)
}

const IFACE: &str = "\
pub interface Parser {
    fn parse(self: &Self, payload: &[u8]) -> u64
}
pub interface Equal {
    fn same(self: &Self, other: &Self) -> bool
}
pub interface Summary {
    fn digest(self: &Self) -> u64
}
";

fn codec(bias: u64) -> String {
    format!(
        "\
import iface

fn bias() -> u64 {{
    {bias}
}}
@derive(iface.Equal, iface.Summary)
pub dylib struct Decoder {{
    pub seed: u64
}}
Decoder : iface.Parser {{
    fn parse(self: &Decoder, payload: &[u8]) -> u64 {{
        self.seed + payload.len().into<u64>() + bias()
    }}
}}
"
    )
}

const DIRECT: &str = "\
dylib codec

pub fn main() -> i64 {
    const first = codec.Decoder { seed: 10 }
    const twin = codec.Decoder { seed: 10 }
    const other = codec.Decoder { seed: 99 }
    (first.parse(\"hello\") + switch first.same(&twin) && !first.same(&other) && !twin.same(&other) {
        true => first.digest() - twin.digest() + 7
        false => 0
    }).as<i64>()
}
";

const FORWARDED: &str = "\
import iface
dylib codec

fn invoke(parser: &iface.Parser, payload: &[u8]) -> u64 {
    parser.parse(payload)
}
fn hash(item: &iface.Summary) -> u64 {
    item.digest()
}
pub fn main() -> i64 {
    const first = codec.Decoder { seed: 10 }
    const twin = codec.Decoder { seed: 10 }
    const other = codec.Decoder { seed: 99 }
    (invoke(&first, \"world\") + switch hash(&first) == hash(&twin) && hash(&first) != hash(&other) && hash(&twin) != hash(&other) {
        true => 9
        false => 0
    }).as<i64>()
}
";

const CLOSURES: &str = "\
enum Grade {
    low
    high
}
interface Mapper<A, B> {
    fn apply(self: &Self, item: A) -> B
}
interface Accum {
    fn add(self: &var Self, item: u64) -> u64
}
interface Async {
    async fn step(self: &var Self, item: u64) -> u64
}
fn run(mapper: &Mapper<u64, u64>, item: u64) -> u64 {
    mapper.apply(item)
}
inline classify(grader: &Mapper<u64, Grade>, item: u64) -> u64 switch grader.apply(item) {
    Grade.low => 2
    Grade.high => 9
}
fn drive(accum: &var Accum, first: u64, second: u64) -> u64 {
    accum.add(first) + accum.add(second)
}
async fn pump(worker: &var Async, first: u64, second: u64) -> u64 {
    worker.step(first).await + worker.step(second).await
}
pub async fn main() -> i64 {
    const scale: u64 = 3
    let sum: u64 = run((x) { x * scale }, scale + 2)
    let total: u64 = 10
    let acc: &var Accum = (x) {
        total += x
        total
    }
    sum += drive(acc, 4, 6)
    sum += total
    const bucketed: &Mapper<u64, Grade> = (x) bucket x {
        0..5 => Grade.low
        _ => Grade.high
    }
    const switched: &Mapper<u64, u64> = (x) switch x == 0 {
        true => 1
        false => 8
    }
    const looped: &Mapper<u64, u64> = (x) loop switch x == 0 {
        true => break 1
        false => break x - 6
    }
    sum += classify(bucketed, 2) + classify(bucketed, 7)
    sum += run(switched, 0) + run(switched, 7) + run(looped, 0) + run(looped, 7)
    let pending: u64 = 5
    let worker: &var Async = async (x) {
        yield()
        pending += x
        pending
    }
    sum += pump(worker, 2, 3).await
    (sum + pending).as<i64>()
}
";

#[test]
fn native() {
    let sandbox = Sandbox::open();
    sandbox.stage("iface.sx", IFACE);
    let libsrc = sandbox.stage("codec.sx", &codec(4));
    let zero = sandbox.stage("direct.sx", DIRECT);
    let vtab = sandbox.stage("forwarded.sx", FORWARDED);
    let sam = sandbox.stage("closures.sx", CLOSURES);
    let (shared, zerobin) = (sandbox.join("codec.so"), sandbox.join("direct"));
    let (vtabbin, sambin) = (sandbox.join("forwarded"), sandbox.join("closures"));
    sandbox.build(None, &libsrc, &shared, true);
    sandbox.build(None, &zero, &zerobin, false);
    sandbox.build(None, &vtab, &vtabbin, false);
    sandbox.build(None, &sam, &sambin, false);
    let zerosnap = fs::read(&zerobin).expect("direct bytes");
    let vtabsnap = fs::read(&vtabbin).expect("forwarded bytes");
    assert_eq!(execute(&zerobin, sandbox.root()).status.code(), Some(26));
    assert_eq!(execute(&vtabbin, sandbox.root()).status.code(), Some(28));
    assert_eq!(execute(&sambin, sandbox.root()).status.code(), Some(118));
    sandbox.stage("codec.sx", &codec(20));
    sandbox.build(None, &libsrc, &shared, true);
    assert_eq!(fs::read(&zerobin).expect("unchanged direct"), zerosnap);
    assert_eq!(fs::read(&vtabbin).expect("unchanged forwarded"), vtabsnap);
    assert_eq!(execute(&zerobin, sandbox.root()).status.code(), Some(42));
    assert_eq!(execute(&vtabbin, sandbox.root()).status.code(), Some(44));
}

#[test]
fn containers() {
    let sandbox = Sandbox::open();
    sandbox.stage("iface.sx", IFACE);
    let libsrc = sandbox.stage("codec.sx", &codec(4));
    let zero = sandbox.stage("direct.sx", DIRECT);
    let vtab = sandbox.stage("forwarded.sx", FORWARDED);
    let sam = sandbox.stage("closures.sx", CLOSURES);
    let (dll, zexe) = (
        sandbox.join("win/codec.dll"),
        sandbox.join("win/direct.exe"),
    );
    let (vexe, sexe) = (sandbox.join("win/fwd.exe"), sandbox.join("win/sam.exe"));
    sandbox.build(Some("windows-x86_64"), &libsrc, &dll, true);
    for (src, dst) in [(&zero, &zexe), (&vtab, &vexe), (&sam, &sexe)] {
        sandbox.build(Some("windows-x86_64"), src, dst, false);
        assert_eq!(&fs::read(dst).expect("pe")[0..2], b"MZ");
    }
    let dllbytes = fs::read(&dll).expect("dll");
    for sym in [
        &b"sx$impl$app$codec$Decoder$app$iface$Parser$parse"[..],
        &b"sx$impl$app$codec$Decoder$app$iface$Equal$same"[..],
        &b"sx$impl$app$codec$Decoder$app$iface$Summary$digest"[..],
    ] {
        assert!(contains(&dllbytes, sym));
    }
    assert!(contains(&fs::read(&zexe).expect("zexe"), b"codec.dll"));
    assert!(contains(&fs::read(&vexe).expect("vexe"), b"codec.dll"));
    let (dylib, zmach) = (sandbox.join("mac/codec.dylib"), sandbox.join("mac/direct"));
    let (vmach, smach) = (sandbox.join("mac/fwd"), sandbox.join("mac/sam"));
    sandbox.build(Some("darwin-aarch64"), &libsrc, &dylib, true);
    for (src, dst) in [(&zero, &zmach), (&vtab, &vmach), (&sam, &smach)] {
        sandbox.build(Some("darwin-aarch64"), src, dst, false);
        let bytes = fs::read(dst).expect("mach");
        let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        assert_eq!(magic, 0xfeed_facf);
        assert!(contains(&bytes, &0xfade_0cc0_u32.to_be_bytes()));
    }
    let machbytes = fs::read(&dylib).expect("dylib");
    assert!(contains(&machbytes, b"@executable_path/codec.dylib\0"));
    let exported = b"_sx$impl$app$codec$Decoder$app$iface$Parser$parse";
    assert!(contains(&machbytes, exported));
}
