use simplex::{Code, check};

#[test]
fn grouped() {
    let escape = "\
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = loop {
        let local = value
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
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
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
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

fn escape(seed: &Mapper, value: u64) -> u64 {
    let saved = seed
    saved = loop {
        let local = value
        let chosen = switch value == 0 {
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
interface Mapper {
    fn apply(self: &Self, value: u64) -> u64
}

inline escape(seed: &Mapper, value: u64) -> &Mapper loop {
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
        true => {
            let alias = action
            let step = base
            step += 1
            alias
        }
        false => {
            let alias = action
            let step = base
            step += 1
            alias
        }
    }
    const task = saved.add(base)
    total = base
    task.await + total
}
";
    assert_eq!(check(loan).unwrap_err().code, Code::Concurrent);

    let awaited = "\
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
        true => {
            let alias = action
            let step = base
            step += 1
            alias
        }
        false => {
            let alias = action
            let step = base
            step += 1
            alias
        }
    }
    const task = saved.add(base)
    let count = task.await
    total = base
    count + total
}
";
    check(awaited).expect("arm alias receiver write after await");
}
