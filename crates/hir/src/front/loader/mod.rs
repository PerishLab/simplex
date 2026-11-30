mod folder;

pub use folder::{Folder, canonicalize, filename, stemname};

use crate::Fault;
use simplex::tree::{Import, Program, Statement};
use simplex::{Code, Finding, Scanner};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Meta {
    pub ns: String,
    pub module: String,
    pub root: PathBuf,
    pub strict: bool,
    pub local: bool,
    pub qualified: bool,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub key: String,
    pub file: String,
    pub meta: Meta,
    pub imports: BTreeMap<String, (String, bool)>,
    pub program: Program,
}

#[derive(Clone, Debug)]
pub struct Dynamic {
    pub library: String,
    pub entry: Source,
    pub support: Vec<Source>,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    pub root: PathBuf,
    pub units: Vec<Source>,
    pub shared: BTreeMap<String, Dynamic>,
}

struct Walk {
    scanner: Scanner,
    ns: String,
    active: BTreeSet<PathBuf>,
    seen: BTreeSet<PathBuf>,
    bundle: Bundle,
}

pub fn load(scanner: Scanner, ns: &str, entry: &Path) -> Result<Bundle, Fault> {
    if !entry.is_file() {
        return Err(Fault::Io(entry.display().to_string()));
    }
    let canonical = canonicalize(entry);
    let root = anchor(&canonical);
    Walk::start(scanner, ns, &root).bundle(&canonical, (1, 1))
}

impl Walk {
    fn start(scanner: Scanner, ns: &str, root: &Path) -> Self {
        Self {
            scanner,
            ns: ns.to_owned(),
            active: BTreeSet::new(),
            seen: BTreeSet::new(),
            bundle: Bundle {
                root: root.to_path_buf(),
                units: Vec::new(),
                shared: BTreeMap::new(),
            },
        }
    }

    fn bundle(mut self, entry: &Path, pos: (usize, usize)) -> Result<Bundle, Fault> {
        self.visit(entry, pos)?;
        Ok(self.bundle)
    }
}

impl Walk {
    fn visit(&mut self, target: &Path, pos: (usize, usize)) -> Result<String, Fault> {
        let key = canonicalize(target);
        let stem = stemname(&key);
        if self.seen.contains(&key) {
            return Ok(stem);
        }
        if !self.active.insert(key.clone()) {
            return Err(Fault::Frontend(Finding {
                code: Code::Cycle,
                line: pos.0,
                column: pos.1,
            }));
        }
        let mut parsed = parse(self.scanner, &self.ns, &self.bundle.root, &key)?;
        let fallback = self.bundle.root.clone();
        let dir = key.parent().unwrap_or(&fallback);
        self.dependencies(dir, &mut parsed)?;
        self.active.remove(&key);
        self.seen.insert(key);
        self.bundle.units.push(parsed);
        Ok(stem)
    }

    fn dependencies(&mut self, dir: &Path, current: &mut Source) -> Result<(), Fault> {
        for item in &current.program.items {
            let Statement::Import(imp) = &item.statement else {
                continue;
            };
            let pos = (item.line, item.column);
            let target = self.locate(dir, imp, pos)?;
            if imp.dynamic {
                let name = self.dynamic(&target, pos)?;
                current.imports.insert(imp.name.clone(), (name, true));
            } else {
                let resolved = self.visit(&target, pos)?;
                current.imports.insert(imp.name.clone(), (resolved, false));
            }
        }
        Ok(())
    }

    fn dynamic(&mut self, target: &Path, pos: (usize, usize)) -> Result<String, Fault> {
        let key = canonicalize(target);
        if self.active.contains(&key) {
            return Err(Fault::Frontend(Finding {
                code: Code::Cycle,
                line: pos.0,
                column: pos.1,
            }));
        }
        let name = stemname(&key);
        if self.bundle.shared.contains_key(&name) {
            return Ok(name);
        }
        self.active.insert(key.clone());
        let sub = Walk::start(self.scanner, &self.ns, &self.bundle.root).bundle(&key, pos)?;
        self.active.remove(&key);
        for (dep, item) in sub.shared {
            self.bundle.shared.entry(dep).or_insert(item);
        }
        let mut units = sub.units;
        let Some(mut entry) = units.pop() else {
            return Err(Fault::Frontend(Finding {
                code: Code::Import,
                line: pos.0,
                column: pos.1,
            }));
        };
        entry.meta.local = false;
        for sup in &mut units {
            sup.meta.local = false;
        }
        let library = format!("{name}.so");
        self.bundle.shared.insert(
            name.clone(),
            Dynamic {
                library,
                entry,
                support: units,
            },
        );
        Ok(name)
    }

    fn locate(&self, dir: &Path, imp: &Import, pos: (usize, usize)) -> Result<PathBuf, Fault> {
        let mut rel = PathBuf::new();
        for seg in &imp.path {
            rel.push(seg);
        }
        rel.set_extension("sx");
        let direct = dir.join(&rel);
        if direct.is_file() {
            return Ok(direct);
        }
        let rooted = self.bundle.root.join(&rel);
        if rooted.is_file() {
            return Ok(rooted);
        }
        if let Some(parent) = dir.parent() {
            let sibling = parent.join("pass").join(&rel);
            if sibling.is_file() {
                return Ok(sibling);
            }
        }
        Err(Fault::Frontend(Finding {
            code: Code::Import,
            line: pos.0,
            column: pos.1,
        }))
    }
}

fn parse(scanner: Scanner, ns: &str, root: &Path, path: &Path) -> Result<Source, Fault> {
    let text = fs::read_to_string(path).map_err(|_| Fault::Io(path.display().to_string()))?;
    let file = filename(path);
    let stem = stemname(path);
    let program =
        simplex::read(scanner, Some(&file), path.parent(), &text).map_err(Fault::Frontend)?;
    Ok(Source {
        key: stem.clone(),
        file,
        meta: Meta {
            ns: ns.to_owned(),
            module: stem,
            root: root.to_path_buf(),
            strict: false,
            local: true,
            qualified: false,
        },
        imports: BTreeMap::new(),
        program,
    })
}

fn anchor(entry: &Path) -> PathBuf {
    entry
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}
