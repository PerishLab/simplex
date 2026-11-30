use super::{LEAF, PROGRAM, Trial};
use simplex::tokenize;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn diagnose(trial: &Trial<'_>, path: &str, source: &str, name: &str) {
    fs::write(trial.root.join(path), source).unwrap();
    let finding = tokenize(source).unwrap_err();
    let result = trial.build(path, "entry.sx", name);
    assert_eq!(result.status.code(), Some(7), "{result:?}");
    assert!(result.stdout.is_empty(), "{result:?}");
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        format!("{path}:{finding}\n")
    );
}

pub(super) fn verify(trial: &Trial<'_>) {
    let path = trial.root.join("changed");
    let before = fs::read(&path).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    let prologue = PROGRAM.replacen("left.step", "$", 1);
    diagnose(trial, "entry.sx", &prologue, "recovered");
    assert!(!trial.root.join("recovered").exists());

    let entry = format!("{PROGRAM}\n// first\n$\n");
    diagnose(trial, "entry.sx", &entry, "changed");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode(), mode);
    trial.execute("changed", 72);

    fs::write(trial.root.join("entry.sx"), PROGRAM).unwrap();
    diagnose(
        trial,
        LEAF,
        "pub fn number() -> i64 { 61 }\n\t\"λ\" export\n// later\n",
        "recovered",
    );
    assert!(!trial.root.join("recovered").exists());

    trial.change(23);
    let result = trial.build("recovered", "entry.sx", "recovered");
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty(), "{result:?}");
    trial.execute("recovered", 34);
}
