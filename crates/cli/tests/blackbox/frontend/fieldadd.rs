use super::super::image;
use super::{Fixture, build, compare, execute};
use std::fs;
use std::path::Path;
use std::process::Command;

struct Row {
    mode: &'static str,
    at: &'static str,
    head: u64,
    flag: u64,
    mark: u64,
    wide: u64,
    byte: u64,
    tail: u64,
}

const fn row(mode: &'static str, at: &'static str, head: u64, packed: (u64, u64, u64)) -> Row {
    Row {
        mode,
        at,
        head,
        flag: 1,
        mark: packed.0,
        wide: packed.1,
        byte: packed.2,
        tail: 20,
    }
}

impl Row {
    fn text(&self) -> String {
        let value = self.mark
            + self.head * 300
            + self.tail * 90_000
            + self.flag * 27_000_000
            + self.byte * 8_100_000_000
            + self.wide * 2_430_000_000_000;
        format!("{value}\n")
    }
}

const PROGRAM: &str = r#"struct Record {
    head: usize
    flag: bool
    mark: usize
    wide: u64
    byte: u8
    tail: usize
}

fn bumphead(record: &var Record) {
    record.head += 1
}

fn bumpmark(record: &var Record, step: usize) {
    record.mark += step
}

fn bumpwide(record: &var Record, step: u64) {
    record.wide += step
}

fn bumpbyte(record: &var Record, step: u8) {
    record.byte += step
}

fn shifted(at: usize, mode: u8) -> usize {
    let wide: u64 = switch mode == 'w' {
        true => 255
        false => 1000
    }
    let byte: u8 = switch mode == 'b' || mode == 's' {
        true => at.as<u8>()
        false => 4
    }
    let record = Record { head: 10, flag: true, mark: 37, wide: wide, byte: byte, tail: 20 }
    switch mode == 'h' {
        true => { bumphead(&var record) }
        false => {}
    }
    switch mode == 'm' {
        true => { bumpmark(&var record, at) }
        false => {}
    }
    switch mode == 'w' {
        true => { bumpwide(&var record, 1) }
        false => {}
    }
    switch mode == 'a' {
        true => { bumpwide(&var record, at.into<u64>()) }
        false => {}
    }
    switch mode == 'b' {
        true => { bumpbyte(&var record, 1) }
        false => {}
    }
    switch mode == 's' {
        true => { bumpbyte(&var record, 10) }
        false => {}
    }
    let bit: usize = switch record.flag {
        true => 1
        false => 0
    }
    record.mark + record.head * 300 + record.tail * 90000 + bit * 27000000 + record.byte.into<usize>() * 8100000000 + record.wide.into<usize>() * 2430000000000
}

pub dylib fn run(source: &[u8], at: usize) -> usize {
    shifted(at, source[0])
}
"#;

const DENIED: &str = "struct Record {\n    mark: usize\n    tail: usize\n}\n\nfn bump(record: &Record) {\n    record.mark += 1\n}\n\npub dylib fn run(source: &[u8], at: usize) -> usize {\n    at + source.len()\n}\n";

const ORDER: &str = r#"struct Cursor {
    at: usize
}

fn step(cursor: &var Cursor) -> usize {
    cursor.at = 17
    2
}

fn bump(cursor: &var Cursor) {
    cursor.at += step(cursor)
}

pub dylib fn run(source: &[u8], at: usize) -> usize {
    let cursor = Cursor { at: 5 }
    bump(&var cursor)
    cursor.at + at - at + source[0].into<usize>() - source[0].into<usize>()
}
"#;

const AGGREGATE: &str = "struct Size {\n    count: usize\n}\n\nstruct Marker {\n    size: Size\n}\n\nfn bump(item: &var Marker, other: Size) {\n    item.size += other\n}\n\npub dylib fn run(source: &[u8], at: usize) -> usize {\n    at + source.len()\n}\n";

const ROWS: &[Row] = &[
    row("h", "0", 11, (37, 1000, 4)),
    row("m", "3", 10, (40, 1000, 4)),
    row("w", "0", 10, (37, 256, 4)),
    row("a", "50", 10, (37, 1050, 4)),
    row("b", "0", 10, (37, 1000, 1)),
    row("b", "200", 10, (37, 1000, 201)),
    row("b", "255", 10, (37, 1000, 0)),
    row("s", "250", 10, (37, 1000, 4)),
];

struct Trial<'a> {
    root: &'a Path,
    tool: &'a image::Tool,
}

impl Trial<'_> {
    fn fields(&self) {
        let fixture = Fixture::stage(self.root, PROGRAM, &[]);
        fixture.seed(&self.root.join("seed.so"));
        let blob = self.root.join("generated.bin");
        let native = self.tool.generate(&blob, &fixture.files);
        assert!(
            native.status.success(),
            "{}",
            String::from_utf8_lossy(&native.stderr)
        );
        let input = self.root.join("input");
        for row in ROWS {
            let mode = row.mode;
            let at = row.at;
            fs::write(&input, mode).unwrap();
            assert_eq!(
                compare(self.root, &input, &["offset", at]),
                row.text().as_bytes(),
                "{mode} {at}"
            );
        }
    }

    fn denied(&self) {
        let home = self.root.join("denied");
        fs::create_dir(&home).unwrap();
        let source = home.join("trial.sx");
        fs::write(&source, DENIED).unwrap();
        let seed = Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(&home)
            .args(["build", "trial.sx", "--dylib", "-o", "denied.so"])
            .output()
            .unwrap();
        assert!(!seed.status.success(), "{seed:?}");
        assert!(String::from_utf8_lossy(&seed.stderr).contains("borrow.mutable"));
        assert!(!home.join("denied.so").exists());
        let blob = home.join("denied.bin");
        let native = self.tool.generate(&blob, &[&source]);
        assert_eq!(native.status.code(), Some(2), "{native:?}");
        assert!(!blob.exists());
    }

    fn order(&self) {
        let home = self.root.join("order");
        fs::create_dir(&home).unwrap();
        let source = home.join("trial.sx");
        fs::write(&source, ORDER).unwrap();
        let seed = home.join("seed.so");
        build(&home, "trial.sx", &seed);
        let blob = home.join("generated.bin");
        let native = self.tool.generate(&blob, &[&source]);
        assert!(
            native.status.success(),
            "{}",
            String::from_utf8_lossy(&native.stderr)
        );
        let input = home.join("input");
        fs::write(&input, "x").unwrap();
        let left = execute(&seed, &input, &["offset", "0"]);
        let right = execute(&blob, &input, &["offset", "0"]);
        assert_eq!(left, b"7\n");
        assert_eq!(right, left);
    }

    fn aggregate(&self) {
        let home = self.root.join("aggregate");
        fs::create_dir(&home).unwrap();
        let source = home.join("trial.sx");
        fs::write(&source, AGGREGATE).unwrap();
        let seed = Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(&home)
            .args(["build", "trial.sx", "--dylib", "-o", "summed.so"])
            .output()
            .unwrap();
        assert!(!seed.status.success(), "{seed:?}");
        assert!(!home.join("summed.so").exists());
        let blob = home.join("summed.bin");
        let native = self.tool.generate(&blob, &[&source]);
        assert_eq!(native.status.code(), Some(2), "{native:?}");
        assert!(!blob.exists());
    }
}

#[test]
fn fieldadd() {
    let temp = tempfile::tempdir().unwrap();
    let tool = image::Tool::open();
    let trial = Trial {
        root: temp.path(),
        tool: &tool,
    };
    trial.fields();
    trial.denied();
    trial.order();
    trial.aggregate();
}
