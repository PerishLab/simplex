use crate::armor::Record;
use crate::runner::Workspace;
use crate::standalone::{Case, record};

pub fn expected() -> Vec<Record> {
    vec![
        record("aggregates", 78, b""),
        record("slices", 95, b""),
        record("assets", 107, b""),
        record("cleanup", 16, b"43!521"),
        record("external", 15, b"simplex-abi\nok!"),
    ]
}

pub fn stage(workspace: &Workspace) -> Vec<Case> {
    workspace.asset("assets/weights.bin", &[11, 22, 33, 44, 55]);
    workspace.asset("data/banner.txt", b"simplex-abi\n");
    let first = workspace.stage("aggregates.sx", aggregates());
    let second = workspace.stage("slices.sx", slices());
    let third = workspace.stage("assets.sx", assets());
    let fourth = workspace.stage("cleanup.sx", cleanup());
    let fifth = workspace.stage("external.sx", external());
    vec![
        Case {
            label: "aggregates",
            entry: first,
            expected: record("aggregates", 78, b""),
        },
        Case {
            label: "slices",
            entry: second,
            expected: record("slices", 95, b""),
        },
        Case {
            label: "assets",
            entry: third,
            expected: record("assets", 107, b""),
        },
        Case {
            label: "cleanup",
            entry: fourth,
            expected: record("cleanup", 16, b"43!521"),
        },
        Case {
            label: "external",
            entry: fifth,
            expected: record("external", 15, b"simplex-abi\nok!"),
        },
    ]
}

fn aggregates() -> &'static str {
    "\
struct Window {
    offset: i64
    length: i64
}
Window : Copy {}
struct Ledger {
    alpha: i64
    beta: i64
    gamma: i64
    delta: i64
}
enum Envelope {
    empty
    code(i64)
    full(Ledger)
}
fn mint(seed: i64) -> Ledger {
    Ledger { alpha: seed, beta: seed * 2, gamma: seed * 3, delta: seed * 4 }
}
fn wrap(active: bool, seed: i64) -> Envelope {
    switch active {
        true => Envelope.full(mint(seed))
        false => Envelope.code(seed)
    }
}
fn adjust(target: &var Ledger, step: i64) {
    target.alpha += step
    target.gamma += step * 2
}
inline unpack(item: Envelope) switch item {
    Envelope.empty => 0
    Envelope.code(value) => value
    Envelope.full(ledger) => ledger.alpha + ledger.beta + ledger.gamma + ledger.delta
}
pub fn main() -> i64 {
    const window = Window { offset: 4, length: 9 }
    let direct = mint(5)
    adjust(&var direct, window.offset)
    direct.alpha + direct.gamma + window.length + unpack(wrap(true, 3)) + unpack(wrap(false, 7))
}
"
}

fn slices() -> &'static str {
    "\
fn trim(payload: &[u8], skip: usize, limit: usize) -> &[u8] {
    &payload[skip..limit]
}
fn paint(target: &var [u8], base: u8) {
    target[0] = base
    target[1] = base + 3
    target[2] = base + 8
}
fn fold(view: &[u8]) -> usize {
    let total: usize = 0
    for index in 0..view.len() { total += view[index].into<usize>() }
    total
}
pub fn main() -> i64 {
    let bytes: List<u8> = [10, 20, 30, 40, 50]
    paint(&var bytes[1..4], 7)
    const middle = trim(&bytes[0..5], 1, 4)
    (fold(middle) + middle.len() + bytes[0].into<usize>() + bytes[4].into<usize>()).as<i64>()
}
"
}

fn assets() -> &'static str {
    "\
const weights = embed(\"assets/weights.bin\")
pub fn main() -> i64 {
    const window = &weights[1..4]
    (weights.len() + weights[0].into<usize>() + window[1].into<usize>() + window.len() + weights[4].into<usize>()).as<i64>()
}
"
}

fn cleanup() -> &'static str {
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
fn peek(guard: &Guard) -> i64 {
    (guard.tag - '0').into<i64>()
}
fn mark(code: u8) -> i64 {
    let slot: u8 = code
    emit(1, &slot, 1).as<i64>()
}
fn scoped(active: bool) -> i64 {
    let first = Guard { tag: '1' }
    let second = Guard { tag: '2' }
    const inner = switch active {
        true => {
            let third = Guard { tag: '3' }
            let fourth = Guard { tag: '4' }
            peek(&third) + peek(&fourth)
        }
        false => 0
    }
    let fifth = Guard { tag: '5' }
    mark('!') + inner + (inner - 7) + peek(&first) + peek(&second) + peek(&fifth)
}
pub fn main() -> i64 {
    scoped(true)
}
"
}

fn external() -> &'static str {
    "\
const banner = embed(\"data/banner.txt\")
extern \"c\" \"write\" fn emit(handle: i32, buffer: &u8, count: usize) -> isize
pub fn main() -> i64 {
    let tail: List<u8> = [111, 107, 33]
    const first = emit(1, &banner[0], banner.len())
    const second = emit(1, &tail[0], 3)
    (first + second + (first - 12) + (second - 3)).as<i64>()
}
"
}
