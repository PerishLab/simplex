use simplex::{Code, check};

#[test]
fn grouped() {
    let escape = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
    saved = loop {
        var local := value
        (switch value == 0 {
            true => break &(x: u64) { x + local }
            false => break seed
        })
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
    saved = loop {
        (switch value == 0 {
            true => break seed
            false => break seed
        })
    }
    saved.apply(value)
}
";
    check(control).expect("grouped block loop yielding outer seed");

    let bound = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> u64 {
    var saved := seed
    saved = loop {
        var local := value
        var chosen := switch value == 0 {
            true => break &(x: u64) { x + local }
            false => seed
        }
        switch chosen.apply(local) == 0 {
            true => break seed
            false => break seed
        }
    }
    saved.apply(value)
}
";
    assert_eq!(check(bound).unwrap_err().code, Code::Escape);

    let returned = "\
Mapper := interface {
    apply: (self: &Self, value: u64) -> u64
}

escape := (seed: &Mapper, value: u64) -> &Mapper loop {
    (switch value == 0 {
        true => break &(x: u64) { x + value }
        false => break seed
    })
}
";
    assert_eq!(check(returned).unwrap_err().code, Code::Escape);
}

#[test]
fn aliases() {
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
    var saved := switch base == 0 {
        true => {
            var alias := action
            var step := base
            step += 1
            alias
        }
        false => {
            var alias := action
            var step := base
            step += 1
            alias
        }
    }
    task := saved.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(loan).unwrap_err().code, Code::Concurrent);

    let awaited = "\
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
        true => {
            var alias := action
            var step := base
            step += 1
            alias
        }
        false => {
            var alias := action
            var step := base
            step += 1
            alias
        }
    }
    task := saved.add(base)
    var count := task.await
    total = base
    count + total
}
";
    check(awaited).expect("arm alias receiver write after await");
}
