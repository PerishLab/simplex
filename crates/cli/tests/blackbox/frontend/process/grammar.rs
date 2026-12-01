use super::{LEAF, PROGRAM, Trial};
use crate::corpus::Stage;
use simplex::Finding;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const ENTRY: &str = "entry.sx";
const OUTPUT: &str = "grammar";
const GOOD: &str = "pub fn number() -> i64 {
    switch true {
        true => 23
        false => 1
    }
}
";
const EARLY: &str = "pub fn number() -> i64 {
    switch true {
        _ => 1
        true => 23
    }
}
";

struct Sample {
    path: &'static str,
    source: String,
    expected: &'static str,
}

impl Sample {
    fn seed(&self) -> Finding {
        let stage = Stage::seed(&self.source);
        assert_eq!(stage.label(), self.expected, "{}", self.source);
        match stage {
            Stage::Scan(finding)
            | Stage::Surface(finding)
            | Stage::Parse(finding)
            | Stage::Control(finding) => finding,
            Stage::Clean => panic!("expected a refusal for {}", self.source),
        }
    }
}

fn samples() -> [Sample; 10] {
    [
        Sample {
            path: ENTRY,
            source: PROGRAM.replace("main() -> i64", "main() -> { i64 }"),
            expected: "parse 4:18: control.syntax",
        },
        Sample {
            path: ENTRY,
            source: PROGRAM.replace("left.step", "left.step as other"),
            expected: "parse 1:18: module.import",
        },
        Sample {
            path: ENTRY,
            source: PROGRAM.replace(
                "step.read() + turn.read()",
                "step.read() ? 41 : turn.read()",
            ),
            expected: "parse 5:17: control.ternary",
        },
        Sample {
            path: ENTRY,
            source: PROGRAM.replace(
                "step.read() + turn.read()",
                "bucket 23 {\n        _ => step.read()\n        23 => turn.read()\n    }",
            ),
            expected: "control 6:9: control.arm",
        },
        Sample {
            path: LEAF,
            source: GOOD.replace("true => 23", "true => 23,"),
            expected: "parse 3:19: control.arm",
        },
        Sample {
            path: LEAF,
            source: "pub fn number() -> i64 {\n    const value = \"λ\" ? 23 : 1\n    value\n}\n"
                .into(),
            expected: "parse 2:24: control.ternary",
        },
        Sample {
            path: LEAF,
            source: EARLY.into(),
            expected: "control 3:9: control.arm",
        },
        Sample {
            path: LEAF,
            source: format!("{EARLY}\nfn broken() -> i64 {{ 23\n"),
            expected: "parse 8:24: control.syntax",
        },
        Sample {
            path: LEAF,
            source: EARLY.replace("true => 23", "true => 23,") + "\nconst value = probe as i64\n",
            expected: "surface 8:21: lexical.cast",
        },
        Sample {
            path: LEAF,
            source: EARLY.replace("true => 23", "true => 23,") + "\n// last\n",
            expected: "scan 8:1: lexical.comment",
        },
    ]
}

impl Trial<'_> {
    fn neighbor(&self) -> Vec<u8> {
        assert_eq!(Stage::seed(PROGRAM), Stage::Clean);
        assert_eq!(Stage::seed(GOOD), Stage::Clean);
        fs::write(self.root.join(LEAF), GOOD).unwrap();
        let bytes = self.produce("grammar neighbor", ENTRY, OUTPUT);
        self.execute(OUTPUT, 34);
        bytes
    }

    pub(super) fn grammar(&self) {
        let before = self.neighbor();
        let output = self.root.join(OUTPUT);
        let mode = fs::metadata(&output).unwrap().permissions().mode();
        for sample in samples() {
            let finding = sample.seed();
            let path = self.root.join(sample.path);
            let source = fs::read(&path).unwrap();
            fs::write(&path, &sample.source).unwrap();
            let result = self.build("grammar refusal", ENTRY, OUTPUT);
            fs::write(&path, source).unwrap();
            assert_eq!(result.status.code(), Some(7), "{result:?}");
            assert!(result.stdout.is_empty(), "{result:?}");
            assert_eq!(
                result.stderr,
                format!("{}:{finding}\n", sample.path).as_bytes(),
                "{}",
                sample.source,
            );
            assert!(fs::read(&output).unwrap() == before, "{finding}");
            assert_eq!(fs::metadata(&output).unwrap().permissions().mode(), mode);
        }
        self.execute(OUTPUT, 34);
    }
}

#[test]
fn calibration() {
    for sample in samples() {
        sample.seed();
    }
    let temp = tempfile::tempdir().unwrap();
    let seed = Trial {
        root: temp.path(),
        producer: Path::new(env!("CARGO_BIN_EXE_simplex")),
    };
    seed.stage();
    seed.neighbor();
}
