#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn open() -> Self {
        Self(tempfile::tempdir().expect("tempdir"))
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn stage(&self, name: &str, source: &str) -> PathBuf {
        let path = self.join(name);
        fs::write(&path, source).expect("write source");
        path
    }

    fn build(&self, entry: &Path, output: &Path, target: Option<&str>, shared: bool) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
        command.arg("build").arg(entry).arg("-o").arg(output);
        if let Some(name) = target {
            command.arg("--target").arg(name);
        }
        if shared {
            command.arg("--dylib");
        }
        let result = command.output().expect("spawn simplex");
        let detail = String::from_utf8_lossy(&result.stderr);
        assert!(
            result.status.success(),
            "build failed: {detail}{}",
            String::from_utf8_lossy(&result.stdout)
        );
    }

    fn reject(&self, entry: &Path, shared: bool) -> String {
        let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
        command
            .arg("build")
            .arg(entry)
            .arg("-o")
            .arg(self.join("rejected"));
        if shared {
            command.arg("--dylib");
        }
        let result = command.output().expect("spawn simplex");
        assert!(!result.status.success(), "build was expected to fail");
        String::from_utf8_lossy(&result.stderr).into_owned()
    }
}

fn program() -> PathBuf {
    Path::new("../..").join("compiler/host.sx")
}

fn caller() -> PathBuf {
    Path::new("tests/blackbox").join("consumer.sx")
}

fn driver(sandbox: &Sandbox) -> PathBuf {
    let source = fs::read_to_string(program()).expect("host source");
    let sample = fs::read_to_string(caller()).expect("consumer source");
    sandbox.stage("host.sx", &source);
    sandbox.stage("main.sx", &sample)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("stat").permissions().mode() & 0o777
}

fn flipped(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|byte| byte ^ 255).collect()
}

fn launch(binary: &Path, dir: &Path, args: &[&str]) -> Output {
    Command::new(binary)
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run host")
}

fn status(binary: &Path, dir: &Path, args: &[&str]) -> i32 {
    launch(binary, dir, args).status.code().expect("exit code")
}

pub(super) fn interpreter(bytes: &[u8]) -> bool {
    let table = u64::from_le_bytes(bytes[32..40].try_into().expect("table")) as usize;
    let stride = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
    let count = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;
    (0..count).any(|index| {
        let slot = table + index * stride;
        u32::from_le_bytes(bytes[slot..slot + 4].try_into().expect("kind")) == 3
    })
}

#[test]
fn plain() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage("plain.sx", "pub fn main() -> i64 { 41 }\n");
    let binary = sandbox.join("plain");
    sandbox.build(&entry, &binary, None, false);
    let bytes = fs::read(&binary).expect("read plain");
    assert_eq!(&bytes[0..4], b"\x7fELF");
    assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 2);
    assert!(!interpreter(&bytes));
    assert!(!bytes.windows(11).any(|part| part == b"sx$rt$count"));
    assert_eq!(status(&binary, sandbox.0.path(), &[]), 41);
}

#[test]
fn host() {
    let sandbox = Sandbox::open();
    let binary = sandbox.join("host");
    sandbox.build(&driver(&sandbox), &binary, None, false);
    let bytes = fs::read(&binary).expect("read host");
    assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 2);
    assert_eq!(u16::from_le_bytes([bytes[18], bytes[19]]), 62);
    assert!(!interpreter(&bytes));
    let root = sandbox.0.path();
    let reference = sandbox.join("reference");
    fs::File::options()
        .create_new(true)
        .write(true)
        .mode(0o644)
        .open(&reference)
        .expect("create reference with the inherited umask");
    let expected = mode(&reference);
    assert_eq!(status(&binary, root, &[]), 2);
    assert_eq!(status(&binary, root, &["only"]), 2);
    assert_eq!(status(&binary, root, &["missing.dat", "out.dat"]), 3);
    assert!(!sandbox.join("out.dat").exists());
    fs::create_dir(sandbox.join("in dir")).expect("mkdir input");
    assert_eq!(status(&binary, root, &["in dir", "copied.dat"]), 5);
    assert_eq!(mode(&sandbox.join("copied.dat")), expected);
    fs::write(sandbox.join("in put.dat"), b"hello\n").expect("write input");
    fs::create_dir(sandbox.join("out dir")).expect("mkdir output");
    assert_eq!(status(&binary, root, &["in put.dat", "out dir"]), 4);
    fs::write(sandbox.join("empty.dat"), b"").expect("write empty");
    assert_eq!(status(&binary, root, &["empty.dat", "empty out.dat"]), 0);
    assert_eq!(
        fs::read(sandbox.join("empty out.dat")).expect("read empty"),
        b""
    );
    assert_eq!(mode(&sandbox.join("empty out.dat")), expected);
    let payload = b"ab\0cde\nfghij";
    fs::write(sandbox.join("a b  c.dat"), payload).expect("write payload");
    assert_eq!(
        status(&binary, root, &["a b  c.dat", "d e  f.dat", "extra"]),
        0
    );
    assert_eq!(
        fs::read(sandbox.join("d e  f.dat")).expect("read copy"),
        flipped(payload)
    );
    assert_eq!(mode(&sandbox.join("d e  f.dat")), expected);
    let marked = [0, 13, 10, 26, 97, 98, 99, 100];
    fs::write(sandbox.join("样例 输入.sx"), marked).expect("write marked");
    assert_eq!(status(&binary, root, &["样例 输入.sx", "样例 输出.sx"]), 0);
    assert_eq!(
        fs::read(sandbox.join("样例 输出.sx")).expect("read marked"),
        flipped(&marked)
    );
    assert_eq!(mode(&sandbox.join("样例 输出.sx")), expected);
}

#[test]
fn counter() {
    let sandbox = Sandbox::open();
    let entry = sandbox.stage(
        "counter.sx",
        "\
pub fn main() -> i64 {
    const address = 0
    const view = address.as<&[u8]>()
    view.len().as<i64>()
}
",
    );
    let detail = sandbox.reject(&entry, false);
    assert!(!detail.is_empty());
}

#[test]
fn library() {
    let sandbox = Sandbox::open();
    let detail = sandbox.reject(&program(), true);
    assert!(
        detail.contains("process"),
        "shared host should be refused: {detail}"
    );
}

#[test]
fn targets() {
    let sandbox = Sandbox::open();
    let entry = driver(&sandbox);
    let windows = sandbox.join("host.exe");
    sandbox.build(&entry, &windows, Some("windows-x86_64"), false);
    let bytes = fs::read(&windows).expect("read exe");
    assert_eq!(&bytes[0..2], b"MZ");
    assert!(holds(&bytes, b"__getmainargs"));
    assert!(holds(&bytes, b"msvcrt.dll"));
    assert!(holds(&bytes, b"_open"));
    let darwin = sandbox.join("host.mach");
    sandbox.build(&entry, &darwin, Some("darwin-aarch64"), false);
    let image = fs::read(&darwin).expect("read mach");
    assert_eq!(&image[0..4], b"\xcf\xfa\xed\xfe");
    assert!(holds(&image, b"_open"));
    assert!(holds(&image, b"/usr/lib/libSystem.B.dylib"));
}

fn holds(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|part| part == needle)
}
