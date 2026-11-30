use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Sandbox {
    handle: tempfile::TempDir,
}

impl Sandbox {
    fn open() -> Self {
        Self {
            handle: tempfile::tempdir().expect("tempdir"),
        }
    }

    fn join(&self, name: &str) -> PathBuf {
        let root = self.handle.path();
        root.join(name)
    }

    fn stage(&self, name: &str, source: &str) -> PathBuf {
        let target = self.join(name);
        fs::write(&target, source).expect("write source");
        let root = self.handle.path();
        if let Err(finding) = simplex::inspect(Some(name), Some(root), source) {
            panic!("invalid specimen {name}: {finding}");
        }
        target
    }

    fn compile(&self, entry: &Path, output: &Path) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
        command.current_dir(self.handle.path());
        command.arg("build");
        command.arg(entry);
        command.arg("-o");
        command.arg(output);
        let result = command.output().expect("spawn simplex");
        let detail = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "build failed: {detail}");
    }
}

fn execute(binary: &Path) -> Output {
    Command::new(binary).output().expect("run child")
}

#[test]
fn sequential() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "sequential.sx",
        "\
interface Transport {
    async fn send(self: &var Self, amount: usize) -> usize
    async fn sync(self: &var Self) -> usize
}
struct Channel {
    queued: usize
}
Channel : Transport {
    async fn send(self: &var Channel, amount: usize) -> usize {
        self.queued += amount
        self.queued
    }
    async fn sync(self: &var Channel) -> usize {
        self.queued
    }
}
struct Packet {
    code: usize
    size: usize
}
async fn meta(code: usize) -> usize {
    code * 3
}
async fn body(size: usize) -> usize {
    size + 11
}
async fn assemble(code: usize, size: usize) -> Packet {
    const first = meta(code)
    const second = body(size)
    Packet { code: first.await, size: second.await }
}
async fn publish<T: Transport>(link: &var T, amount: usize) -> usize {
    link.send(amount).await + link.sync().await
}
pub async fn main() -> i64 {
    let channel = Channel { queued: 4 }
    const packet = assemble(7, 19).await
    const sent = publish(&var channel, packet.code).await
    (sent + (sent - 50) + packet.size).as<i64>()
}
",
    );
    let binary = sandbox.join("sequential");
    sandbox.compile(&entry, &binary);
    assert_eq!(execute(&binary).status.code(), Some(80));
}

#[test]
fn gather() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "gather.sx",
        "\
extern \"c\" \"write\" fn emit(handle: i32, buffer: &u8, count: usize) -> isize
fn mark(code: u8) {
    let slot: u8 = code
    emit(1, &slot, 1)
}
async fn step(first: u8, second: u8, value: u64) -> u64 {
    mark(first)
    yield()
    mark(second)
    value
}
async fn scale(seed: u64) -> u64 {
    yield()
    seed * 5
}
pub async fn main() -> i64 {
    const pair = [step('A', 'C', 11), step('B', 'D', 22)].all().await
    const seeds: List<u64> = [2, 4, 6]
    const mapped = seeds.map((item) { scale(item) }).all().await
    (pair[0] + pair[1] + mapped[0] + mapped[1] + mapped[2] + (seeds.len() - 3).into<u64>()).as<i64>()
}
",
    );
    let binary = sandbox.join("gather");
    sandbox.compile(&entry, &binary);
    let result = execute(&binary);
    assert_eq!(result.status.code(), Some(93));
    assert_eq!(result.stdout, b"ABCD");
}

#[test]
fn cancellation() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "cancellation.sx",
        "\
extern \"c\" \"write\" fn emit(handle: i32, buffer: &u8, count: usize) -> isize
interface Drop {
    fn drop(self: &var Self)
}
struct Guard {
    tag: u8
}
Guard : Drop {
    fn drop(self: &var Guard) {
        emit(1, &self.tag, 1)
    }
}
fn mark(code: u8) {
    let slot: u8 = code
    emit(1, &slot, 1)
}
fn peek(guard: &Guard) -> u64 {
    (guard.tag - '0').into<u64>()
}
async fn slow(outer: u8, inner: u8, start: u8) -> u64 {
    let first = Guard { tag: outer }
    let second = Guard { tag: inner }
    mark(start)
    yield()
    yield()
    mark('X')
    peek(&first) + peek(&second)
}
async fn fast(banner: u8, winner: u64) -> u64 {
    mark(banner)
    winner
}
pub async fn main() -> i64 {
    const winner = [slow('1', '2', 'a'), slow('3', '4', 'b'), fast('W', 77)].race().await
    (winner + (winner - 77)).as<i64>()
}
",
    );
    let binary = sandbox.join("cancellation");
    sandbox.compile(&entry, &binary);
    let result = execute(&binary);
    assert_eq!(result.status.code(), Some(77));
    assert_eq!(result.stdout, b"abW4321");
}

#[test]
fn recycling() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "recycling.sx",
        "\
enum Step {
    done
    more
}
inline pace(index: u64) bucket {
    index >= 32 => Step.done
    _ => Step.more
}
async fn slow(value: u64) -> u64 {
    yield()
    yield()
    value + 100
}
async fn fast(value: u64) -> u64 {
    value
}
async fn round(index: u64) -> u64 {
    const won = [slow(index), fast(index + 1)].race().await
    won + (won - index - 1)
}
pub async fn main() -> i64 {
    let index: u64 = 0
    let total: u64 = 0
    loop switch pace(index) {
        Step.done => break (total % 200).as<i64>()
        Step.more => {
            total += round(index).await
            index += 1
        }
    }
}
",
    );
    let binary = sandbox.join("recycling");
    sandbox.compile(&entry, &binary);
    assert_eq!(execute(&binary).status.code(), Some(128));
}
