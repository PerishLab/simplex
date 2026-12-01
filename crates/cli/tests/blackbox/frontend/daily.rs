use simplex_package::archive::{self, digest};
use simplex_package::{Manifest, Seal};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

fn run(tool: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(tool)
        .env_clear()
        .env("PATH", root.join("absent"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("exec {tool:?}: {error}"))
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn workflow() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    stage(Path::new("../../compiler"), &root.join("compiler"));
    fs::write(root.join("main.sx"), "pub fn main() -> i64 {\n    5\n}\n").unwrap();
    fs::write(root.join("bad.sx"), "// note\n").unwrap();
    fs::write(
        root.join("ask.sx"),
        "pub fn main() -> i64 {\n    1 ? 2 : 3\n}\n",
    )
    .unwrap();
    fs::create_dir(root.join("pkg")).unwrap();
    let manifest = "\
schema = \"simplex.lemma/v1\"

[lemma]
scope = \"perish\"
name = \"demo\"
version = \"1.0.0\"
channel = \"stable\"
";
    fs::write(root.join("pkg/simplex.toml"), manifest).unwrap();
    fs::write(
        root.join("pkg/value.sx"),
        "fn hidden() -> i64 {\n    1\n}\n",
    )
    .unwrap();
    fs::create_dir(root.join("open")).unwrap();
    fs::write(root.join("open/simplex.toml"), manifest).unwrap();
    fs::write(
        root.join("open/shown.sx"),
        "pub fn shown() -> i64 {\n    1\n}\n",
    )
    .unwrap();
    fs::create_dir(root.join("home")).unwrap();

    let built = run(
        Path::new(env!("CARGO_BIN_EXE_simplex")),
        root,
        &["build", "compiler/process.sx", "-o", "daily"],
    );
    assert_eq!(code(&built), 0, "seed build {}", text(&built.stderr));
    let daily = root.join("daily");
    exercise(&daily, root);

    let next = run(
        &daily,
        root,
        &["build", "compiler/process.sx", "-o", "next"],
    );
    assert_eq!(code(&next), 0, "successor {}", text(&next.stderr));
    exercise(&root.join("next"), root);
}

fn exercise(tool: &Path, root: &Path) {
    let bad = run(tool, root, &["check", "bad.sx"]);
    assert_eq!(code(&bad), 7, "check reject {}", text(&bad.stderr));
    assert!(
        text(&bad.stderr).contains("lexical.comment"),
        "{}",
        text(&bad.stderr)
    );
    assert!(bad.stdout.is_empty(), "{}", text(&bad.stdout));

    let ask = run(tool, root, &["check", "ask.sx"]);
    assert_eq!(code(&ask), 7, "check ternary {}", text(&ask.stderr));
    assert!(
        text(&ask.stderr).contains("control.ternary"),
        "{}",
        text(&ask.stderr)
    );
    assert!(ask.stdout.is_empty(), "{}", text(&ask.stdout));

    let askformat = run(tool, root, &["format", "ask.sx"]);
    assert_eq!(
        code(&askformat),
        7,
        "format ternary {}",
        text(&askformat.stderr)
    );
    assert!(askformat.stdout.is_empty(), "{}", text(&askformat.stdout));
    assert!(
        text(&askformat.stderr).contains("control.ternary"),
        "{}",
        text(&askformat.stderr)
    );

    let clean = run(tool, root, &["check", "main.sx"]);
    assert_eq!(code(&clean), 0, "check {}", text(&clean.stderr));
    assert_eq!(text(&clean.stdout), "checked main.sx\n");

    let formatted = run(tool, root, &["format", "main.sx"]);
    assert_eq!(code(&formatted), 0, "format {}", text(&formatted.stderr));
    assert_eq!(formatted.stdout, fs::read(root.join("main.sx")).unwrap());

    let oracle = Path::new(env!("CARGO_BIN_EXE_simplex"));
    fs::write(root.join("wide.sx"), "pub fn main() -> i64 {\n  37\n}\n").unwrap();
    fs::write(
        root.join("tight.sx"),
        "fn mix(left:u64,right:u64)->u64{left+right*2}\n",
    )
    .unwrap();
    fs::write(
        root.join("nested.sx"),
        "pub fn main() -> i64 {\n  switch 1 {\n    1 => {\n      2\n    }\n    _ => 0\n  }\n}\n",
    )
    .unwrap();
    for name in ["wide.sx", "tight.sx", "nested.sx"] {
        let expected = run(oracle, root, &["format", name]);
        assert_eq!(code(&expected), 0, "seed {name} {}", text(&expected.stderr));
        let actual = run(tool, root, &["format", name]);
        assert_eq!(code(&actual), 0, "format {name} {}", text(&actual.stderr));
        assert_eq!(actual.stdout, expected.stdout, "{name}");
        assert_ne!(actual.stdout, fs::read(root.join(name)).unwrap(), "{name}");
    }
    fs::write(
        root.join("wide-once.sx"),
        &run(tool, root, &["format", "wide.sx"]).stdout,
    )
    .unwrap();
    let again = run(tool, root, &["format", "wide-once.sx"]);
    assert_eq!(code(&again), 0, "format again {}", text(&again.stderr));
    assert_eq!(again.stdout, fs::read(root.join("wide-once.sx")).unwrap());

    let messy = run(tool, root, &["format", "bad.sx"]);
    assert_eq!(code(&messy), 7, "format reject {}", text(&messy.stderr));
    assert!(messy.stdout.is_empty(), "{}", text(&messy.stdout));

    let usage = run(tool, root, &["seal", "pkg"]);
    assert_eq!(code(&usage), 2, "seal usage {}", text(&usage.stderr));

    let denied = run(tool, root, &["seal", "open", "--source", "shown.sx"]);
    assert_eq!(code(&denied), 7, "public {}", text(&denied.stderr));
    assert!(
        text(&denied.stderr).contains("public surface"),
        "{}",
        text(&denied.stderr)
    );

    let sealed = run(tool, root, &["seal", "pkg", "--source", "value.sx"]);
    assert_eq!(code(&sealed), 0, "seal {}", text(&sealed.stderr));
    let document =
        Seal::parse(&text(&sealed.stdout)).unwrap_or_else(|_| panic!("{}", text(&sealed.stdout)));
    assert_eq!(sealed.stdout, document.render().as_bytes());

    let home = root.join("home");
    fs::remove_dir_all(&home).ok();
    fs::create_dir(&home).unwrap();
    let published = run(
        tool,
        root,
        &["publish", "pkg", "--home", "home", "--source", "value.sx"],
    );
    assert_eq!(code(&published), 0, "publish {}", text(&published.stderr));
    assert_eq!(
        text(&published.stdout),
        "published perish/demo/1.0.0/stable\n"
    );
    let archive = fs::read(home.join("source.tar")).unwrap();
    let metadata = fs::read(home.join("seal.toml")).unwrap();
    assert_eq!(metadata, sealed.stdout);
    assert_eq!(document.source, digest(&archive));
    let loaded = Manifest::load(&root.join("pkg")).unwrap();
    let (expected, hash) = archive::pack(&root.join("pkg"), &loaded).unwrap();
    assert_eq!(archive, expected, "ustar diverges from the seed packer");
    assert_eq!(document.source, hash);
    let contract = simplex_package::surface::extract(&root.join("pkg"), &loaded).unwrap();
    assert_eq!(document.api, contract.api);
    assert_eq!(document.abi, contract.abi);
    let mode = fs::metadata(home.join("seal.toml"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o755);

    let again = run(
        tool,
        root,
        &["publish", "pkg", "--home", "home", "--source", "value.sx"],
    );
    assert_eq!(code(&again), 13, "create-only {}", text(&again.stderr));
    assert!(
        text(&again.stderr).contains("object already exists"),
        "{}",
        text(&again.stderr)
    );
    assert_eq!(fs::read(home.join("source.tar")).unwrap(), archive);
    assert_eq!(fs::read(home.join("seal.toml")).unwrap(), metadata);
}
