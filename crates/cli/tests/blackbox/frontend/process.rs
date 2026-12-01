mod diagnostic;

use super::super::host::interpreter;
use simplex_package::archive::digest;
use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ENTRY: &str = "compiler/process.sx";
const PROGRAM: &str = "import left.step\nimport right.turn\n\npub fn main() -> i64 {\n    step.read() + turn.read()\n}\n";
const IMPORT: &str = "import value\n\npub fn read() -> i64 {\n    value.number()\n}\n";
const LEAF: &str = "left/value.sx";
const LIMIT: &str = r#"
import os
import resource
import signal
import sys

resource.setrlimit(resource.RLIMIT_FSIZE, (64, 64))
signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
os.execve(sys.argv[2], sys.argv[2:], {"PATH": sys.argv[1]})
"#;

fn survey(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            files.extend(survey(&path));
        } else if path.extension().is_some_and(|kind| kind == "sx") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn stage(source: &Path, root: &Path) {
    for path in survey(source) {
        let dest = root.join(path.strip_prefix(source).unwrap());
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(path, dest).unwrap();
    }
}

fn inventory(root: &Path) -> Vec<(String, String)> {
    survey(root)
        .into_iter()
        .map(|path| {
            let hash = digest(&fs::read(&path).unwrap());
            (path.strip_prefix(root).unwrap().display().to_string(), hash)
        })
        .collect()
}

fn record(inputs: &[(String, String)]) {
    let records = inputs
        .iter()
        .map(|(name, hash)| format!("{hash}  {name}"))
        .collect::<Vec<_>>();
    let names = inputs
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>();
    println!(
        "inputs_sha256={} files={}",
        digest(records.join("\n").as_bytes()),
        names.join(",")
    );
}

struct Trial<'a> {
    root: &'a Path,
    producer: &'a Path,
}

impl Trial<'_> {
    fn run(&self, label: &str, args: &[&str]) -> Output {
        let mut command = Command::new(self.producer);
        command.env_clear().env("PATH", self.root.join("absent"));
        self.capture(label, args, command)
    }

    fn capture(&self, label: &str, args: &[&str], mut command: Command) -> Output {
        let binary = self.producer;
        let hash = digest(&fs::read(binary).unwrap());
        println!(
            "run={label} producer={} sha256={hash} args={args:?}",
            binary.display()
        );
        let result = command
            .current_dir(self.root)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("{label}: exec {binary:?}: {error}"));
        println!(
            "run={label} status={} stdout={:?} stderr={:?}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        result
    }

    fn build(&self, label: &str, entry: &str, name: &str) -> Output {
        let inputs = inventory(self.root);
        record(&inputs);
        let result = self.run(label, &["build", entry, "-o", name]);
        assert_eq!(inventory(self.root), inputs, "{label} modified the sources");
        result
    }

    fn produce(&self, label: &str, entry: &str, name: &str) -> Vec<u8> {
        let result = self.build(label, entry, name);
        assert!(result.status.success(), "{name}: {result:?}");
        let path = self.root.join(name);
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        println!(
            "output={path:?} bytes={} sha256={}",
            bytes.len(),
            digest(&bytes)
        );
        assert!(bytes.len() >= 64, "short ELF: {path:?}");
        assert_eq!(&bytes[..7], b"\x7fELF\x02\x01\x01", "{path:?}");
        assert_eq!(&bytes[16..20], &[2, 0, 62, 0], "{path:?}");
        assert!(!interpreter(&bytes), "{path:?}");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "{path:?}");
        bytes
    }

    fn stage(&self) {
        for (path, source) in [
            ("entry.sx", PROGRAM),
            ("left/step.sx", IMPORT),
            (
                "right/turn.sx",
                "import steady\n\npub fn read() -> i64 {\n    steady.number()\n}\n",
            ),
            ("right/steady.sx", "pub fn number() -> i64 { 11 }\n"),
        ] {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
    }

    fn change(&self, value: i32) {
        fs::write(
            self.root.join(LEAF),
            format!("pub fn number() -> i64 {{ {value} }}\n"),
        )
        .unwrap();
    }

    fn sample(&self, label: &str, value: i32) -> Vec<u8> {
        self.change(value);
        let bytes = self.produce(label, "entry.sx", label);
        self.execute(label, value + 11);
        bytes
    }

    fn execute(&self, label: &str, expected: i32) {
        let program = self.root.join(label);
        let result = Trial {
            root: self.root,
            producer: &program,
        }
        .run(label, &[]);
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
    }

    fn preserve(&self, before: &[u8]) {
        let path = self.root.join("changed");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        self.change(61);
        let inputs = inventory(self.root);
        record(&inputs);
        let mut command = Command::new("python3");
        command
            .env_clear()
            .args(["-I", "-c", LIMIT])
            .arg(self.root.join("absent"))
            .arg(self.producer);
        let result = self.capture(
            "RLIMIT_FSIZE=64",
            &["build", "entry.sx", "-o", "changed"],
            command,
        );
        assert_eq!(result.status.code(), Some(6), "{result:?}");
        assert_eq!(inventory(self.root), inputs);
        let kept = fs::read(&path).unwrap();
        let retained = fs::metadata(&path).unwrap().permissions().mode();
        println!(
            "retained={path:?} bytes={} sha256={} mode={retained:o}",
            kept.len(),
            digest(&kept)
        );
        assert!(
            kept == before,
            "replacement changed {path:?} after a partial write"
        );
        assert_eq!(retained, mode);
        self.execute("changed", 48);
        let after = self.produce("retry", "entry.sx", "changed");
        assert!(after != before);
        self.execute("changed", 72);
    }

    fn refuse(&self, label: &str, name: &str) {
        let result = self.build(label, "entry.sx", name);
        assert!(
            result.status.code().is_some_and(|code| code != 0),
            "{result:?}"
        );
    }

    fn errors(&self) {
        let leaf = self.root.join(LEAF);
        let misplaced = self.root.join("right/value.sx");
        fs::rename(&leaf, &misplaced).unwrap();
        self.refuse("missing module", "missing");
        assert!(!self.root.join("missing").exists());
        fs::write(&leaf, b"pub fn number() -> i64 {\n").unwrap();
        self.refuse("bad source", "malformed");
        assert!(!self.root.join("malformed").exists());
        fs::rename(misplaced, leaf).unwrap();
        let blocked = self.root.join("blocked");
        fs::create_dir(&blocked).unwrap();
        self.refuse("blocked output", "blocked");
        assert!(blocked.is_dir());
    }

    fn occupy(&self) {
        fs::File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.root.join("changed"))
            .unwrap();
    }
}

#[test]
fn reference() {
    let temp = tempfile::tempdir().unwrap();
    let trial = Trial {
        root: temp.path(),
        producer: Path::new(env!("CARGO_BIN_EXE_simplex")),
    };
    trial.stage();
    let original = trial.sample("reference", 19);
    trial.occupy();
    let changed = trial.sample("changed", 37);
    assert!(original != changed);
}

#[test]
fn generations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    stage(Path::new("../../compiler"), &root.join("compiler"));
    assert!(
        root.join(ENTRY).is_file(),
        "missing cold-start input {ENTRY}"
    );
    let seed = Trial {
        root,
        producer: Path::new(env!("CARGO_BIN_EXE_simplex")),
    };
    seed.produce("bootstrap", ENTRY, "simplex");

    let producer = root.join("simplex");
    let compiler = Trial {
        root,
        producer: &producer,
    };
    let first = compiler.produce("generation 1", ENTRY, "next");
    fs::rename(root.join("next"), &producer).unwrap();
    let second = compiler.produce("generation 2", ENTRY, "next");
    assert!(first == second, "generated compiler generations differ");
    fs::rename(root.join("next"), &producer).unwrap();

    let folder = root.join("user");
    let trial = Trial {
        root: &folder,
        producer: &producer,
    };
    trial.stage();
    let original = trial.sample("original", 19);
    trial.occupy();
    let changed = trial.sample("changed", 37);
    assert!(original != changed);
    trial.preserve(&changed);
    trial.lexical();
    trial.layout();
    trial.errors();
}
