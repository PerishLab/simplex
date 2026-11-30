use simplex::{Code, check};

#[test]
fn receivers() {
    let loan = "\
interface Accum {
    async fn add(self: &var Self, value: u64) -> u64
}

async fn clash(base: u64) -> u64 {
    let total = base
    let action: &var Accum = async (x) {
        total += x
        total
    }
    const task = action.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(loan).unwrap_err().code, Code::Concurrent);

    let control = "\
interface Accum {
    async fn add(self: &var Self, value: u64) -> u64
}

async fn clash(base: u64) -> u64 {
    let total = base
    let action: &var Accum = async (x) {
        total += x
        total
    }
    const task = action.add(base)
    let count = task.await
    total = base
    count + total
}
";
    check(control).expect("receiver write after await");

    let grouped = "\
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
    let saved = (action)
    run((saved), total)
}
";
    assert_eq!(check(grouped).unwrap_err().code, Code::Conflict);

    let inferred = "\
interface Accum {
    async fn add(self: &var Self, value: u64) -> u64
}

async fn clash(base: u64) -> u64 {
    let total = base
    let action: &var Accum = async (x) {
        total += x
        total
    }
    let saved = switch base == 0 {
        true => action
        false => action
    }
    const task = saved.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(inferred).unwrap_err().code, Code::Concurrent);

    let after = "\
interface Accum {
    async fn add(self: &var Self, value: u64) -> u64
}

async fn clash(base: u64) -> u64 {
    let total = base
    let action: &var Accum = async (x) {
        total += x
        total
    }
    let saved = switch base == 0 {
        true => action
        false => action
    }
    const task = saved.add(base)
    let count = task.await
    total = base
    count + total
}
";
    check(after).expect("inferred receiver write after await");
}

#[test]
fn yielded() {
    let escape = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = switch value == 0 {
        true => {
            let local = value
            &(x: u64) { x + local }
        }
        false => seed
    }
    saved.apply(value)
}
";
    assert_eq!(check(escape).unwrap_err().code, Code::Escape);

    let control = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = switch value == 0 {
        true => {
            seed
        }
        false => seed
    }
    saved.apply(value)
}
";
    check(control).expect("yielded outer seed");

    let aliased = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    switch value == 0 {
        true => {
            let local = value
            let action: &Mapper = (x) { x + local }
            saved = action
        }
        false => saved.apply(value)
    }
    saved.apply(value)
}
";
    assert_eq!(check(aliased).unwrap_err().code, Code::Escape);

    let loopblock = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = loop {
        let local = value
        switch value == 0 {
            true => break &(x: u64) { x + local }
            false => break seed
        }
    }
    saved.apply(value)
}
";
    assert_eq!(check(loopblock).unwrap_err().code, Code::Escape);

    let loopcontrol = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = loop {
        switch value == 0 {
            true => break seed
            false => break seed
        }
    }
    saved.apply(value)
}
";
    check(loopcontrol).expect("block loop yielding outer seed");
}

#[test]
fn calls() {
    let block = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline choose(first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

fn escape(seed: &Mapper, value: u64) -> &Mapper {
    choose(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(block).unwrap_err().code, Code::Escape);

    let looped = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline choose(first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

inline escape(seed: &Mapper, value: u64) -> &Mapper loop switch value == 0 {
    true => break seed
    false => break choose(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(looped).unwrap_err().code, Code::Escape);

    let control = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline choose(first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

inline escape(seed: &Mapper, value: u64) -> &Mapper loop switch value == 0 {
    true => break seed
    false => break choose(seed, seed, false)
}
";
    check(control).expect("call returning parameter borrow");

    let groupedcallee = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline choose(first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

fn escape(seed: &Mapper, value: u64) -> &Mapper {
    (choose)(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(groupedcallee).unwrap_err().code, Code::Escape);
}
