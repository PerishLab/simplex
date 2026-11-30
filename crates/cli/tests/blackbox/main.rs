mod corpus;
mod digest;
mod modules;
mod scanner;

use std::process::Command;

#[test]
fn cli() {
    let out = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .arg("check")
        .arg("../../cases")
        .output()
        .expect("spawn simplex");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("verified 9 domains (42 pass, 154 reject)"));
}

#[test]
fn refusal() {
    use std::fs;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.sx"),
        "import middle\n\npub main := () -> i64 {\n    middle.read()\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("middle.sx"),
        "import leaf\n\npub read := () -> i64 {\n    leaf.value()\n}\n",
    )
    .unwrap();
    fs::write(root.join("leaf.sx"), "name := 1\n\t\"λ\" export\n").unwrap();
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
