pub fn source() -> &'static str {
    "\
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
"
}
