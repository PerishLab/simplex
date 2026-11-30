use simplex::{Code, check};

#[test]
fn loans() {
    let rebind = "\
interface Accum {
    fn add(self: &var Self, value: u64) -> u64
}

fn run(accum: &var Accum, value: u64) -> u64 {
    accum.add(value)
}

fn broken(base: u64) -> u64 {
    let total = base
    let action: &var Accum = (x) {
        total += x
        total
    }
    let saved = action
    total = base
    run(saved, base)
}
";
    assert_eq!(check(rebind).unwrap_err().code, Code::Conflict);

    let same = "\
interface Accum {
    fn add(self: &var Self, value: u64) -> u64
}

fn run(accum: &var Accum, value: u64) -> u64 {
    accum.add(value)
}

fn broken(base: u64) -> u64 {
    let total = base
    let action: &var Accum = (x) {
        total += x
        total
    }
    let saved = action
    run(saved, total)
}
";
    assert_eq!(check(same).unwrap_err().code, Code::Conflict);

    let pending = "\
interface Accum {
    async fn add(self: &var Self, value: u64) -> u64
}

async fn step(accum: &var Accum, value: u64) -> u64 {
    accum.add(value).await
}

async fn clash(base: u64) -> u64 {
    let total = base
    let action: &var Accum = async (x) {
        total += x
        total
    }
    const task = step(action, base)
    total = base
    task.await + total
}
";
    assert_eq!(check(pending).unwrap_err().code, Code::Concurrent);

    let iface = "\
interface Accum {
    fn add(self: &var Self, value: u64) -> u64
}

fn run(accum: &var Accum, value: u64) -> u64 {
    accum.add(value)
}

fn broken(action: &var Accum, base: u64) -> u64 {
    run((x) { action.add(x) }, action.add(base))
}
";
    assert_eq!(check(iface).unwrap_err().code, Code::Conflict);
}

#[test]
fn escapes() {
    let looped = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline escape(seed: &Mapper, value: u64) -> &Mapper loop switch value == 0 {
    true => break seed
    false => break &(x: u64) { x + value }
}
";
    assert_eq!(check(looped).unwrap_err().code, Code::Escape);

    let switched = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline escape(seed: &Mapper, value: u64) -> &Mapper switch value == 0 {
    true => seed
    false => &(x: u64) { x + value }
}
";
    assert_eq!(check(switched).unwrap_err().code, Code::Escape);

    let lexical = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    switch value == 0 {
        true => {
            let local = value
            saved = &(x: u64) { x + local }
        }
        false => saved.apply(value)
    }
    saved.apply(value)
}
";
    assert_eq!(check(lexical).unwrap_err().code, Code::Escape);
}

#[test]
fn targets() {
    assert_eq!(
        check("const broken: &Missing = (x) { x + 1 }\n")
            .unwrap_err()
            .code,
        Code::Conformance
    );
    let local = "\
fn broken(base: u64) -> u64 {
    let action: &Missing = (x) { x + base }
    action.apply(base)
}
";
    assert_eq!(check(local).unwrap_err().code, Code::Conformance);

    let callable = "\
fn run(accept: fn(fn(u64) -> u64) -> u64, base: u64) -> u64 {
    accept((x) { x + base })
}
";
    check(callable).expect("contextual callable parameter");

    let valid = "\
interface Mapper<T> {
    fn apply(self: &Self, value: T) -> T
}

interface Runner<T> {
    fn run(self: &Self, mapper: &Mapper<T>) -> T
}

fn demo(runner: &Runner<bool>) -> bool {
    runner.run((x) { x })
}
";
    check(valid).expect("generic interface method sam");

    let mismatch = "\
interface Mapper<T> {
    fn apply(self: &Self, value: T) -> T
}

interface Runner<T> {
    fn run(self: &Self, mapper: &Mapper<T>) -> T
}

fn demo(runner: &Runner<bool>) -> bool {
    runner.run((x) { x + 1 })
}
";
    assert_eq!(check(mismatch).unwrap_err().code, Code::Coercion);

    let voided = "\
interface Accum {
    fn add(self: &var Self, value: u64)
}

fn run(accum: &var Accum, value: u64) {
    accum.add(value)
}

fn broken(base: u64) -> u64 {
    let total = base
    run((x) -> u64 {
        total += x
        total
    }, base)
    total
}
";
    assert_eq!(check(voided).unwrap_err().code, Code::Conformance);

    assert_eq!(check("import _\n").unwrap_err().code, Code::Import);
    assert_eq!(check("dylib _\n").unwrap_err().code, Code::Boundary);
}
