mod corpus;
mod digest;
mod frontend;
mod host;
mod image;
mod modules;
mod scanner;
mod slice;
mod spine;

use std::process::Command;

#[test]
fn cli() {
    let out = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir("../..")
        .arg("check")
        .arg("cases")
        .output()
        .expect("spawn simplex");
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.trim_end(), "verified 9 domains (42 pass, 157 reject)");
}

#[test]
fn refusal() {
    use std::fs;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.sx"),
        "import middle\n\npub fn main() -> i64 {\n    middle.read()\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("middle.sx"),
        "import leaf\n\npub fn read() -> i64 {\n    leaf.value()\n}\n",
    )
    .unwrap();
    fs::write(root.join("leaf.sx"), "const name = 1\n\t\"λ\" export\n").unwrap();
    let refused = |entry: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(root)
            .args([
                "build",
                entry,
                "--target",
                "windows-x86_64",
                "--home",
                "cache",
                "-o",
                "trial",
            ])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(
            String::from_utf8(out.stderr).unwrap().trim(),
            "2:7: module.visibility"
        );
    };
    refused("leaf.sx");
    refused("main.sx");
    fs::write(root.join("simplex.toml"), "schema = \"simplex.lemma/v1\"\n[lemma]\nscope = \"perish\"\nname = \"trial\"\nversion = \"1.0.0\"\nchannel = \"canary\"\n[dependencies]\n").unwrap();
    refused(".");
    assert!(!root.join("trial").exists());
}

#[test]
fn binding() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let module = root.join("limits.sx");
    let binary = root.join(format!("sample{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(
        root.join("main.sx"),
        "import limits\n\npub fn main() -> i64 {\n    (limits.bound + limits.read()).as<i64>()\n}\n",
    )
    .unwrap();
    let build = || {
        Command::new(env!("CARGO_BIN_EXE_simplex"))
            .current_dir(root)
            .args(["build", "main.sx", "-o"])
            .arg(&binary)
            .output()
            .unwrap()
    };
    for value in [17, 43] {
        let source = format!(
            "pub const bound: usize = {value}\n\npub fn read() -> usize {{\n    bound\n}}\n"
        );
        std::fs::write(&module, source).unwrap();
        let output = build();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            Command::new(&binary).status().unwrap().code(),
            Some(value * 2)
        );
    }
    std::fs::write(
        &module,
        "pub let bound: usize = 17\n\npub fn read() -> usize {\n    bound\n}\n",
    )
    .unwrap();
    let rejected = build();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("module.storage"));
}
