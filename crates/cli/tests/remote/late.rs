use crate::armor::Record;
use crate::runner::Workspace;
use crate::standalone::{Case, record};

pub fn expected() -> Vec<Record> {
    vec![
        record("sequential", 80, b""),
        record("gather", 93, b"ABCD"),
        record("cancellation", 77, b"abW4321"),
        record("recycling", 128, b""),
        record("closures", 118, b""),
        record("initial", 94, b""),
        record("swapped", 130, b""),
    ]
}

pub fn stage(workspace: &Workspace) -> Vec<Case> {
    let first = workspace.stage("sequential.sx", sequential());
    let second = workspace.stage("gather.sx", gather());
    let third = workspace.stage("cancellation.sx", cancellation());
    let fourth = workspace.stage("recycling.sx", recycling());
    let fifth = workspace.stage("closures.sx", crate::closures::source());
    vec![
        Case {
            label: "sequential",
            entry: first,
            expected: record("sequential", 80, b""),
        },
        Case {
            label: "gather",
            entry: second,
            expected: record("gather", 93, b"ABCD"),
        },
        Case {
            label: "cancellation",
            entry: third,
            expected: record("cancellation", 77, b"abW4321"),
        },
        Case {
            label: "recycling",
            entry: fourth,
            expected: record("recycling", 128, b""),
        },
        Case {
            label: "closures",
            entry: fifth,
            expected: record("closures", 118, b""),
        },
    ]
}

pub fn library(bias: u64, salt: u8) -> String {
    format!(
        "\
pub dylib struct Header {{
    pub magic: u32
    pub scale: u32
}}
pub dylib interface Codec {{
    fn encode(self: &Self, input: &[u8], output: &var [u8]) -> usize
}}
fn bias() -> u64 {{
    {bias}
}}
fn salt() -> u8 {{
    {salt}
}}
pub dylib fn digest(header: &Header) -> u64 {{
    header.magic.into<u64>() * header.scale.into<u64>() + bias()
}}
pub dylib fn transcode(engine: &Codec, input: &[u8], output: &var [u8]) -> usize {{
    const written = engine.encode(input, &var output[0..2])
    output[0] = output[0] + salt()
    written + (written - written)
}}
"
    )
}

pub fn caller() -> &'static str {
    "\
dylib codec

struct Cipher {
    key: u8
}
Cipher : codec.Codec {
    fn encode(self: &Cipher, input: &[u8], output: &var [u8]) -> usize {
        output[0] = input[0] ^ self.key
        output[1] = input[1] ^ self.key
        2
    }
}
pub fn main() -> i64 {
    const header = codec.Header { magic: 6, scale: 7 }
    const cipher = Cipher { key: 5 }
    let input: List<u8> = [12, 9, 4, 1]
    let output: List<u8> = [0, 0, 0, 0]
    let count: usize = codec.transcode(&cipher, &input[0..2], &var output[0..2])
    count += codec.transcode(&cipher, &input[2..4], &var output[2..4])
    (codec.digest(&header) + header.magic.into<u64>() + count.into<u64>() + output[0].into<u64>() + output[1].into<u64>() + output[2].into<u64>() + output[3].into<u64>()).as<i64>()
}
"
}

fn sequential() -> &'static str {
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
"
}

fn gather() -> &'static str {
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
"
}

fn cancellation() -> &'static str {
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
"
}

fn recycling() -> &'static str {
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
"
}
