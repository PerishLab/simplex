use super::{LEAF, PROGRAM, Trial};
use simplex::{Finding, surface, tokenize};
use std::fs;
use std::os::unix::fs::PermissionsExt;

impl Trial<'_> {
    fn diagnose(&self, path: &str, source: &str, name: &str) -> Finding {
        let finding = tokenize(source)
            .and_then(|tokens| surface::check(&tokens))
            .unwrap_err();
        fs::write(self.root.join(path), source).unwrap();
        let result = self.build(path, "entry.sx", name);
        assert_eq!(result.status.code(), Some(7), "{result:?}");
        assert!(result.stdout.is_empty(), "{result:?}");
        assert_eq!(
            String::from_utf8(result.stderr).unwrap(),
            format!("{path}:{finding}\n")
        );
        finding
    }

    pub(super) fn lexical(&self) {
        let path = self.root.join("changed");
        let before = fs::read(&path).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        let prologue = PROGRAM.replacen("left.step", "$", 1);
        self.diagnose("entry.sx", &prologue, "recovered");
        assert!(!self.root.join("recovered").exists());

        let entry = format!("{PROGRAM}\n// first\n$\n");
        self.diagnose("entry.sx", &entry, "changed");
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode(), mode);
        self.execute("changed", 72);

        fs::write(self.root.join("entry.sx"), PROGRAM).unwrap();
        let leaf = "pub fn number() -> i64 { 61 }\n\t\"λ\" export\n// later\n";
        self.diagnose(LEAF, leaf, "recovered");
        assert!(!self.root.join("recovered").exists());

        self.change(23);
        let result = self.build("recovered", "entry.sx", "recovered");
        assert!(result.status.success(), "{result:?}");
        assert!(result.stderr.is_empty(), "{result:?}");
        self.execute("recovered", 34);
    }

    pub(super) fn layout(&self) {
        let path = self.root.join("changed");
        let before = fs::read(&path).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        let entry = PROGRAM.replace(
            "step.read() + turn.read()",
            "step.read()\n    + turn.read()\n    \"λ\".as<u8>()",
        );
        let finding = self.diagnose("entry.sx", &entry, "changed");
        assert_eq!(finding.to_string(), "7:9: lexical.cast");
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode(), mode);
        self.execute("changed", 72);

        fs::write(self.root.join("entry.sx"), PROGRAM).unwrap();
        let leaf = "pub fn number() -> i64 {\n    23\n    + 1\n}\n";
        let finding = self.diagnose(LEAF, leaf, "fresh");
        assert_eq!(finding.to_string(), "3:5: lexical.continuation");
        assert!(!self.root.join("fresh").exists());

        let leaf = "pub fn number() -> i64 {\n    23 +\n        3\n}\n";
        assert!(surface::check(&tokenize(leaf).unwrap()).is_ok());
        fs::write(self.root.join(LEAF), leaf).unwrap();
        self.produce("legal continuation", "entry.sx", "fresh");
        self.execute("fresh", 37);
        self.precedence(&entry);
        fs::write(self.root.join("entry.sx"), PROGRAM).unwrap();
    }

    fn precedence(&self, entry: &str) {
        let leaf = self.root.join(LEAF);
        let original = fs::read(&leaf).unwrap();
        fs::write(&leaf, "pub fn number() -> i64 { 42 as i64 }\n").unwrap();
        let source = format!("{entry}\n// last\n");
        let finding = self.diagnose("entry.sx", &source, "unwritten");
        assert_eq!(finding.to_string(), "10:1: lexical.comment");
        fs::write(&leaf, "import left::step\n").unwrap();
        self.diagnose("entry.sx", &source, "unwritten");
        assert!(!self.root.join("unwritten").exists());
        fs::write(leaf, original).unwrap();

        let mut source = PROGRAM.replacen("left.step", "left::step", 1);
        source.extend(std::iter::repeat_n(' ', (1 << 20) - source.len()));
        let finding = self.diagnose("entry.sx", &source, "unwritten");
        assert_eq!(finding.to_string(), "1:12: module.import");
        assert!(!self.root.join("unwritten").exists());
    }
}
