use super::super::{image, scanner};
use super::{Fixture, MODULES, PARSER, pipeline};
use crate::corpus::Stage;
use std::fs;
use std::path::{Path, PathBuf};

const WRAPPER: &str = r#"import front.bundle
import modules

pub dylib fn run(data: &[u8], files: &[modules.File], words: &var [u64], bytes: &var [u8]) -> usize {
    bundle.image(data, files, words, bytes)
}
"#;

const PROCESS: &str = r#"import front.bundle
import modules

pub dylib fn run(data: &[u8], files: &[modules.File], words: &var [u64], bytes: &var [u8]) -> usize {
    bundle.process(data, files, words, bytes)
}
"#;

fn directory(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir(&path).unwrap();
    path
}

fn produce(producer: &Path, output: &Path, root: &Path, files: &[PathBuf]) {
    let result = image::Producer {
        path: producer,
        symbol: "sx$app$trial$run",
    }
    .run(root, output, files);
    let evidence = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success(),
        "generating {output:?} with {producer:?} exited {}\n{evidence}{}",
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
    print!("{evidence}");
}

fn refuse(producer: &Path, root: &Path, signature: &str) {
    let output = root.join("refused.bin");
    let compiler = image::Producer {
        path: producer,
        symbol: "sx$app$trial$run",
    };
    for (body, expected) in [
        ("23\n    + 1", "surface 3:5: lexical.continuation"),
        ("23 ? 7 : 9", "parse 2:8: control.ternary"),
        (
            "switch true {\n        _ => 1\n        true => 23\n    }",
            "control 3:9: control.arm",
        ),
    ] {
        let source = format!("{signature} {{\n    {body}\n}}\n");
        assert_eq!(Stage::seed(&source).label(), expected);
        let fixture = Fixture::stage(root, &source, &[]);
        let result = compiler.run(root, &output, &fixture.files);
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(
            result
                .stdout
                .ends_with(b"refused with both output buffers intact\n"),
            "{result:?}"
        );
        assert!(!output.exists());
    }
}

fn buffers(producer: &Path, root: &Path) {
    refuse(
        producer,
        &directory(root, "refusal"),
        "pub dylib fn run() -> i64",
    );

    let target = directory(root, "process");
    let fixture = Fixture::tree(&target, PROCESS);
    let native = target.join("process.bin");
    produce(producer, &native, &target, &fixture.files);
    refuse(
        &native,
        &directory(root, "rejected"),
        "pub fn main() -> i64",
    );
}

#[test]
fn generations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let sources = directory(root, "compiler");
    let compiler = Fixture::tree(&sources, WRAPPER);
    let seed = root.join("bootstrap.so");
    compiler.seed(&seed);

    let first = root.join("first.bin");
    let second = root.join("second.bin");
    let third = root.join("third.bin");
    produce(&seed, &first, &sources, &compiler.files);
    produce(&first, &second, &sources, &compiler.files);
    produce(&second, &third, &sources, &compiler.files);
    let expected = fs::read(&first).unwrap();
    for artifact in [&second, &third] {
        assert!(
            fs::read(artifact).unwrap() == expected,
            "{artifact:?} differs from {first:?}"
        );
    }
    buffers(&second, &directory(root, "buffers"));

    let parser = directory(root, "parser");
    let emitter = directory(root, "emitter");
    let parser = Fixture::stage(&parser, PARSER, MODULES);
    let emitter = Fixture::stage(&emitter, pipeline::EMITTER, pipeline::MODULES);
    let cases = pipeline::inputs(root);
    let reference = directory(root, "reference");
    let parse = reference.join("parser.so");
    let emit = reference.join("emitter.so");
    parser.seed(&parse);
    emitter.seed(&emit);
    pipeline::run(&reference, "seed", [&parse, &emit], &cases);

    scanner::build(&reference);
    let escapes = [root.join("accepted"), root.join("rejected")];
    fs::write(&escapes[0], br#""\n""#).unwrap();
    fs::write(&escapes[1], br#""\q""#).unwrap();
    let records = scanner::records(&reference, &escapes);
    assert_eq!(records, "6 4 1\ndone\n9 2 1\ndone\n");
    let files = ["scan.sx", "ascii.sx"].map(|name| sources.join(name));
    for producer in [first, second, third] {
        let run = directory(root, producer.file_stem().unwrap().to_str().unwrap());
        let scan = run.join("scan.bin");
        produce(&producer, &scan, &sources, &files);
        assert_eq!(scanner::scan(&scan, &escapes), records, "{producer:?}");
        let parse = run.join("parser.bin");
        let emit = run.join("emitter.bin");
        produce(&producer, &parse, parser.root, &parser.files);
        produce(&producer, &emit, emitter.root, &emitter.files);
        pipeline::run(&run, "native", [&parse, &emit], &cases);
        pipeline::compare(&run, &reference, &cases);
    }
}
