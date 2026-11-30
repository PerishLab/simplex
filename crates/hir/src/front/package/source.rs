use super::Linker;
use crate::Fault;
use crate::front::loader::{Folder, Meta, Source, filename};
use crate::plan::Linked;
use simplex::tree::Import;
use simplex::{Code, Finding};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn locate(
    package: &Linked,
    dir: &Path,
    imp: &Import,
    pos: (usize, usize),
) -> Result<PathBuf, Fault> {
    let direct = Folder(dir).resolve(&imp.path);
    if direct.is_file() {
        return Ok(direct);
    }
    let rooted = Folder(&package.root).resolve(&imp.path);
    rooted
        .is_file()
        .then_some(rooted)
        .ok_or_else(|| fault(Code::Import, pos))
}

impl Linker<'_> {
    pub(super) fn read(
        &self,
        package: &Linked,
        path: &Path,
        local: bool,
        pos: (usize, usize),
    ) -> Result<Source, Fault> {
        let text = fs::read_to_string(path).map_err(|_| fault(Code::Import, pos))?;
        let file = filename(path);
        let program =
            simplex::read(self.scanner, Some(&file), None, &text).map_err(Fault::Frontend)?;
        let ns = package.coordinate.namespace();
        let module = Folder(&package.root).module(path);
        let key = format!("{ns}${module}");
        Ok(Source {
            key,
            file,
            meta: Meta {
                ns,
                module,
                root: package.root.clone(),
                strict: true,
                local,
                qualified: true,
            },
            imports: BTreeMap::new(),
            program,
        })
    }
}

pub(super) fn fault(code: Code, pos: (usize, usize)) -> Fault {
    Fault::Frontend(Finding {
        code,
        line: pos.0,
        column: pos.1,
    })
}
