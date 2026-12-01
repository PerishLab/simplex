use std::fs;
use std::path::{Path, PathBuf};

const CASES: &[(&str, &str, &str)] = &[
    (
        "scan before surface",
        "left<right\nvalue as i64\n\"λ\" $",
        "scan 3:6: lexical.character",
    ),
    (
        "casts before angles and lines",
        "+ value\nleft<right\n\"λ\".as<u8>()",
        "surface 3:5: lexical.cast",
    ),
    (
        "angles before lines",
        "+ value\nleft<right",
        "surface 2:6: lexical.spacing",
    ),
    (
        "first token within casts",
        "source::path\nprobe!()\nvalue as i64",
        "surface 1:7: module.import",
    ),
    ("attached macro", "probe!()", "surface 1:1: comptime.macro"),
    ("detached bang", "probe !value", "clean"),
    (
        "directive alias",
        "import source as item\npub dylib source as item",
        "clean",
    ),
    (
        "negative literal",
        "((\n    -12\n)).into<u64>()",
        "surface 3:3: lexical.cast",
    ),
    ("expression conversion", "(value + 1).as<i64>()", "clean"),
    ("qualified conversion", "source.as<u64>()", "clean"),
    ("nested generics", "Map<Text, List<u64>> = value", "clean"),
    (
        "shift and comparison",
        "left << right\nleft < right\nleft > right",
        "clean",
    ),
    (
        "bound generic",
        "value := <T>\nvalue = <T>\nasync <T> body",
        "clean",
    ),
    (
        "generic line break",
        "List<u64\n>",
        "surface 1:9: lexical.spacing",
    ),
    (
        "open generic at end",
        "List<u64",
        "surface 1:6: lexical.spacing",
    ),
    (
        "attached after close",
        "List<u64>next",
        "surface 1:9: lexical.spacing",
    ),
    (
        "grouped leading",
        "(\n    + value\n)\n[\n    .field\n]",
        "clean",
    ),
    ("unary leaders", "-value\n&value", "clean"),
    (
        "detached unary leader",
        "& value",
        "surface 1:1: lexical.continuation",
    ),
    (
        "trailing over empty lines",
        "left +\n\n  right\nsource.\n  field",
        "clean",
    ),
    (
        "trailing at end",
        "left +\n\n",
        "surface 1:6: lexical.continuation",
    ),
    (
        "unmatched square bracket",
        "\"λ\" ]",
        "surface 1:6: lexical.character",
    ),
    ("empty file", "", "clean"),
];

pub(super) fn stage(root: &Path) -> Vec<(PathBuf, &'static str)> {
    CASES
        .iter()
        .map(|&(name, source, expected)| {
            let path = root.join(format!("{name}.sx"));
            fs::write(&path, source).unwrap();
            (path, expected)
        })
        .collect()
}
