use super::{Sandbox, execute};

#[test]
fn allocation() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "filled.sx",
        r#"extern "c" "sx$rt$free" fn release(base: &u64, size: usize)

fn filled(value: u64) -> u64 {
    value + 1
}

fn measure(count: usize, value: u64) -> u64 {
    let items = List.filled(count, filled(value))
    const size = items.len()
    switch size > 0 {
        true => {
            let sum = items[0] + items[size - 1]
            release(&items[0], size * 8)
            sum
        }
        false => 0
    }
}

pub fn main() -> i64 {
    (measure(313, 20) + measure(0, 10) + measure(18446744073709551615, 9)).as<i64>()
}
"#,
    );
    let binary = sandbox.join("program");
    sandbox.build(None, &entry, &binary, false);
    assert_eq!(execute(&binary, sandbox.root()).status.code(), Some(42));
}
