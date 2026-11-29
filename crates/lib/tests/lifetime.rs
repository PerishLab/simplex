use simplex::{Code, check};

#[test]
fn receivers() {
    let loan = "\
Accum := interface {
    add: async (self: &var Self, value: u64) -> u64
}

clash := async (base: u64) -> u64 {
    var total := base
    var action: &var Accum = async (x) {
        total += x
        total
    }
    task := action.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(loan).unwrap_err().code, Code::Concurrent);

    let control = "\
Accum := interface {
    add: async (self: &var Self, value: u64) -> u64
}

clash := async (base: u64) -> u64 {
    var total := base
    var action: &var Accum = async (x) {
        total += x
        total
    }
    task := action.add(base)
    var count := task.await
    total = base
    count + total
}
";
    check(control).expect("receiver write after await");

    let grouped = "\
Accum := interface {
    add: (self: &var Self, value: u64) -> u64
}

run := (accum: &var Accum, value: u64) -> u64 {
    accum.add(value)
}

broken := (base: u64) -> u64 {
    var total := base
    var action: &var Accum = (x) {
        total += x
        total
    }
    var saved := (action)
    run((saved), total)
}
";
    assert_eq!(check(grouped).unwrap_err().code, Code::Conflict);

    let inferred = "\
Accum := interface {
    add: async (self: &var Self, value: u64) -> u64
}

clash := async (base: u64) -> u64 {
    var total := base
    var action: &var Accum = async (x) {
        total += x
        total
    }
    var saved := switch base == 0 {
        true => action
        false => action
    }
    task := saved.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(inferred).unwrap_err().code, Code::Concurrent);

    let after = "\
Accum := interface {
    add: async (self: &var Self, value: u64) -> u64
}

clash := async (base: u64) -> u64 {
    var total := base
    var action: &var Accum = async (x) {
        total += x
        total
    }
    var saved := switch base == 0 {
        true => action
        false => action
    }
    task := saved.add(base)
    var count := task.await
    total = base
    count + total
}
";
    check(after).expect("inferred receiver write after await");
}

#[test]
fn yielded() {
    let escape = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
    saved = switch value == 0 {
        true => {
            var local := value
            &(x: u64) { x + local }
        }
        false => seed
    }
    saved.apply(value)
}
";
    assert_eq!(check(escape).unwrap_err().code, Code::Escape);

    let control = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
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
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
    switch value == 0 {
        true => {
            var local := value
            var action: &Mapper = (x) { x + local }
            saved = action
        }
        false => saved.apply(value)
    }
    saved.apply(value)
}
";
    assert_eq!(check(aliased).unwrap_err().code, Code::Escape);

    let loopblock = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
    saved = loop {
        var local := value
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
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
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
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

choose := (first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

escape := (seed: &Mapper, value: u64) -> &Mapper {
    choose(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(block).unwrap_err().code, Code::Escape);

    let looped = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

choose := (first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

escape := (seed: &Mapper, value: u64) -> &Mapper loop switch value == 0 {
    true => break seed
    false => break choose(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(looped).unwrap_err().code, Code::Escape);

    let control = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

choose := (first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

escape := (seed: &Mapper, value: u64) -> &Mapper loop switch value == 0 {
    true => break seed
    false => break choose(seed, seed, false)
}
";
    check(control).expect("call returning parameter borrow");

    let groupedcallee = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

choose := (first: &Mapper, second: &Mapper, flag: bool) -> &Mapper switch flag {
    true => first
    false => second
}

escape := (seed: &Mapper, value: u64) -> &Mapper {
    (choose)(seed, (x) { x + value }, false)
}
";
    assert_eq!(check(groupedcallee).unwrap_err().code, Code::Escape);
}
