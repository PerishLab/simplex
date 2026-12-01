use super::Fixture;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn survey(root: &Path) -> Vec<PathBuf> {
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

pub(super) fn stage(source: &Path, root: &Path) {
    for path in survey(source) {
        let dest = root.join(path.strip_prefix(source).unwrap());
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(path, dest).unwrap();
    }
}

impl<'a> Fixture<'a> {
    pub(crate) fn tree(root: &'a Path, wrapper: &str) -> Self {
        stage(Path::new("../../compiler"), root);
        let mut files = survey(root);
        let entry = root.join("trial.sx");
        fs::write(&entry, wrapper).unwrap();
        files.insert(0, entry);
        Self { root, files }
    }
}
