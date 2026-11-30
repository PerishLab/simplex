use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) struct Sandbox(tempfile::TempDir);

impl Sandbox {
    pub(super) fn open() -> Self {
        Self(tempfile::tempdir().expect("tempdir"))
    }

    pub(super) fn join(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub(super) fn stage(&self, name: &str, source: &str) -> PathBuf {
        let target = self.join(name);
        fs::write(&target, source).expect("write source");
        if let Err(finding) = simplex::inspect(Some(name), Some(self.0.path()), source) {
            panic!("invalid specimen {name}: {finding}");
        }
        target
    }

    pub(super) fn compile(&self, entry: &Path, output: Option<&Path>, shared: bool) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
        command.current_dir(self.0.path());
        command.args(["build", "--target", "windows-x86_64"]);
        command.arg(entry);
        if shared {
            command.arg("--dylib");
        }
        if let Some(target) = output {
            command.arg("-o").arg(target);
        }
        let result = command.output().expect("spawn simplex");
        let detail = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "build failed: {detail}");
    }
}
