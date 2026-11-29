pub fn source() -> &'static str {
    "\
Grade := enum {
    low
    high
}
Mapper<A, B> := interface {
    apply: (self: &Self, item: A) -> B
}
Accum := interface {
    add: (self: &var Self, item: u64) -> u64
}
Async := interface {
    step: async (self: &var Self, item: u64) -> u64
}
run := (mapper: &Mapper<u64, u64>, item: u64) -> u64 {
    mapper.apply(item)
}
classify := (grader: &Mapper<u64, Grade>, item: u64) -> u64 switch grader.apply(item) {
    Grade.low => 2
    Grade.high => 9
}
drive := (accum: &var Accum, first: u64, second: u64) -> u64 {
    accum.add(first) + accum.add(second)
}
pump := async (worker: &var Async, first: u64, second: u64) -> u64 {
    worker.step(first).await + worker.step(second).await
}
pub main := async () -> i64 {
    scale: u64 = 3
    var sum: u64 = run((x) { x * scale }, scale + 2)
    var total: u64 = 10
    var acc: &var Accum = (x) {
        total += x
        total
    }
    sum += drive(acc, 4, 6)
    sum += total
    bucketed: &Mapper<u64, Grade> = (x) bucket x {
        0..5 => Grade.low
        _ => Grade.high
    }
    switched: &Mapper<u64, u64> = (x) switch x == 0 {
        true => 1
        false => 8
    }
    looped: &Mapper<u64, u64> = (x) loop switch x == 0 {
        true => break 1
        false => break x - 6
    }
    sum += classify(bucketed, 2) + classify(bucketed, 7)
    sum += run(switched, 0) + run(switched, 7) + run(looped, 0) + run(looped, 7)
    var pending: u64 = 5
    var worker: &var Async = async (x) {
        yield()
        pending += x
        pending
    }
    sum += pump(worker, 2, 3).await
    (sum + pending).as<i64>()
}
"
}
