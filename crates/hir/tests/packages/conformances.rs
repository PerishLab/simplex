use super::support::{check, expectcode, node, write};
use simplex::Code;
use simplex_hir::{Graph, Mangle, build};
use simplex_ir::Linkage;
use simplex_package::Coordinate;
use std::collections::BTreeMap;
use tempfile::tempdir;

fn stage(root: &std::path::Path) -> (Coordinate, BTreeMap<Coordinate, simplex_hir::Linked>) {
    let ifacedir = root.join("iface");
    let jsondir = root.join("codec.json");
    write(
        &ifacedir,
        "contract.sx",
        concat!(
            "pub Parser := interface {\n    parse: (self: &Self, payload: &[u8]) -> u64\n}\n\n",
            "pub Equal := interface {\n    same: (self: &Self, other: &Self) -> bool\n}\n\n",
            "pub Summary := interface {\n    digest: (self: &Self) -> u64\n}\n",
        ),
    );
    write(
        &jsondir,
        "json.sx",
        concat!(
            "import iface.contract\n\n",
            "@derive(contract.Equal, contract.Summary)\n",
            "pub dylib Decoder := struct {\n    pub seed: u64\n}\n\n",
            "Decoder : contract.Parser {\n",
            "    parse: (self: &Decoder, payload: &[u8]) -> u64 {\n",
            "        self.seed + payload.len().into<u64>()\n",
            "    }\n",
            "}\n",
        ),
    );
    let iface = node("perish/iface/1.0.0/stable", &ifacedir, &[]);
    let json = node(
        "perish/codec.json/1.0.0/stable",
        &jsondir,
        &[("iface", "perish/iface/1.0.0/stable")],
    );
    let coord = json.coordinate.clone();
    let mut packages = BTreeMap::new();
    packages.insert(iface.coordinate.clone(), iface);
    packages.insert(json.coordinate.clone(), json);
    (coord, packages)
}

#[test]
fn direct() {
    let scratch = tempdir().expect("tempdir");
    let (jsoncoord, packages) = stage(scratch.path());
    let appdir = scratch.path().join("app");
    write(
        &appdir,
        "main.sx",
        concat!(
            "dylib json.json\n\n",
            "pub main := () -> i64 {\n",
            "    first := json.Decoder { seed: 7 }\n",
            "    twin := json.Decoder { seed: 7 }\n",
            "    (first.parse(\"abc\") + switch first.same(&twin) {\n",
            "        true => first.digest() - twin.digest() + 3\n",
            "        false => 0\n",
            "    }).as<i64>()\n",
            "}\n",
        ),
    );
    let root = node(
        "perish/app/1.0.0/stable",
        &appdir,
        &[("json", "perish/codec.json/1.0.0/stable")],
    );
    let plan = build(&Graph { root, packages }, false).expect("build direct");
    assert_eq!(plan.dynamics.len(), 1);
    let ins = Coordinate::parse("perish/iface/1.0.0/stable")
        .unwrap()
        .namespace();
    let ns = jsoncoord.namespace();
    let stem = jsoncoord.stem();
    let parsesym = Mangle::method(
        &Mangle::table(&ns, "json", "Decoder", &format!("{ins}$contract$Parser")),
        "parse",
    );
    let samesym = Mangle::method(
        &Mangle::table(&ns, "json", "Decoder", &format!("{ins}$contract$Equal")),
        "same",
    );
    let digsym = Mangle::method(
        &Mangle::table(&ns, "json", "Decoder", &format!("{ins}$contract$Summary")),
        "digest",
    );
    for sym in [&parsesym, &samesym, &digsym] {
        assert!(
            plan.dynamics[0]
                .1
                .functions
                .iter()
                .any(|f| f.symbol == *sym && f.linkage == Linkage::Exported)
        );
        assert!(
            plan.module
                .externals
                .iter()
                .any(|e| e.symbol == *sym && e.linkage == Linkage::Dynamic(stem.clone()))
        );
    }
    assert!(plan.module.tables.is_empty());
    check(&plan.stem, &plan.module, false);
    check(&stem, &plan.dynamics[0].1, true);
}

#[test]
fn vtable() {
    let scratch = tempdir().expect("tempdir");
    let (jsoncoord, packages) = stage(scratch.path());
    let appdir = scratch.path().join("vtable");
    write(
        &appdir,
        "main.sx",
        concat!(
            "import iface.contract\n",
            "dylib json.json\n\n",
            "invoke := (parser: &contract.Parser, data: &[u8]) -> u64 {\n",
            "    parser.parse(data)\n",
            "}\n\n",
            "hash := (item: &contract.Summary) -> u64 {\n",
            "    item.digest()\n",
            "}\n\n",
            "pub main := () -> i64 {\n",
            "    decoder := json.Decoder { seed: 11 }\n",
            "    (invoke(&decoder, \"xy\") + hash(&decoder) - hash(&decoder)).as<i64>()\n",
            "}\n",
        ),
    );
    let root = node(
        "perish/app/1.0.0/stable",
        &appdir,
        &[
            ("iface", "perish/iface/1.0.0/stable"),
            ("json", "perish/codec.json/1.0.0/stable"),
        ],
    );
    let plan = build(&Graph { root, packages }, false).expect("build forwarding vtable");
    assert_eq!(plan.module.tables.len(), 2);
    for table in &plan.module.tables {
        assert!(table.symbol.starts_with("sx$vt$fwd$"));
        for method in &table.methods {
            assert!(
                plan.module
                    .functions
                    .iter()
                    .any(|f| f.symbol == *method && f.linkage == Linkage::Internal)
            );
        }
    }
    let stem = jsoncoord.stem();
    check(&plan.stem, &plan.module, false);
    check(&stem, &plan.dynamics[0].1, true);
}

#[test]
fn ambiguous() {
    let scratch = tempdir().expect("tempdir");
    let depdir = scratch.path().join("dep");
    let appdir = scratch.path().join("app");
    write(
        &depdir,
        "codec.sx",
        concat!(
            "pub Alpha := interface {\n    score: (self: &Self) -> u64\n}\n\n",
            "pub Beta := interface {\n    score: (self: &Self) -> u64\n}\n\n",
            "pub dylib Item := struct {\n    pub code: u64\n}\n\n",
            "Item : Alpha {\n    score: (self: &Item) -> u64 {\n        self.code + 1\n    }\n}\n\n",
            "Item : Beta {\n    score: (self: &Item) -> u64 {\n        self.code + 2\n    }\n}\n",
        ),
    );
    write(
        &appdir,
        "main.sx",
        concat!(
            "dylib dep.codec\n\n",
            "pub main := () -> i64 {\n",
            "    item := codec.Item { code: 5 }\n",
            "    (item.score() + item.code).as<i64>()\n",
            "}\n",
        ),
    );
    let dep = node("perish/dep/1.0.0/stable", &depdir, &[]);
    let root = node(
        "perish/app/1.0.0/stable",
        &appdir,
        &[("dep", "perish/dep/1.0.0/stable")],
    );
    let mut packages = BTreeMap::new();
    packages.insert(dep.coordinate.clone(), dep);
    expectcode(&Graph { root, packages }, Code::Conformance);
}

#[test]
fn qualified() {
    let scratch = tempdir().expect("tempdir");
    let alphadir = scratch.path().join("alpha");
    let betadir = scratch.path().join("beta");
    let jsondir = scratch.path().join("codec.json");
    let appdir = scratch.path().join("app");
    write(
        &alphadir,
        "alpha.sx",
        "pub Parser := interface {\n    parse: (self: &Self, x: u64) -> u64\n}\n",
    );
    write(
        &betadir,
        "beta.sx",
        "pub Parser := interface {\n    parse: (self: &Self, x: u64) -> u64\n}\n",
    );
    write(
        &jsondir,
        "json.sx",
        concat!(
            "import alpha.alpha\n",
            "import beta.beta\n\n",
            "pub dylib Decoder := struct {\n    pub seed: u64\n}\n\n",
            "Decoder : alpha.Parser {\n    parse: (self: &Decoder, x: u64) -> u64 {\n        self.seed + x + 1\n    }\n}\n\n",
            "Decoder : beta.Parser {\n    parse: (self: &Decoder, x: u64) -> u64 {\n        self.seed + x + 2\n    }\n}\n",
        ),
    );
    write(
        &appdir,
        "main.sx",
        concat!(
            "import alpha.alpha\n",
            "import beta.beta\n",
            "dylib json.json\n\n",
            "first := (p: &alpha.Parser, x: u64) -> u64 {\n    p.parse(x)\n}\n\n",
            "second := (p: &beta.Parser, x: u64) -> u64 {\n    p.parse(x)\n}\n\n",
            "pub main := () -> i64 {\n",
            "    decoder := json.Decoder { seed: 10 }\n",
            "    (first(&decoder, 2) + second(&decoder, 2)).as<i64>()\n",
            "}\n",
        ),
    );
    let alpha = node("perish/alpha/1.0.0/stable", &alphadir, &[]);
    let beta = node("perish/beta/1.0.0/stable", &betadir, &[]);
    let json = node(
        "perish/codec.json/1.0.0/stable",
        &jsondir,
        &[
            ("alpha", "perish/alpha/1.0.0/stable"),
            ("beta", "perish/beta/1.0.0/stable"),
        ],
    );
    let root = node(
        "perish/app/1.0.0/stable",
        &appdir,
        &[
            ("alpha", "perish/alpha/1.0.0/stable"),
            ("beta", "perish/beta/1.0.0/stable"),
            ("json", "perish/codec.json/1.0.0/stable"),
        ],
    );
    let (ans, bns, jns) = (
        alpha.coordinate.namespace(),
        beta.coordinate.namespace(),
        json.coordinate.namespace(),
    );
    let stem = json.coordinate.stem();
    let mut packages = BTreeMap::new();
    packages.insert(alpha.coordinate.clone(), alpha);
    packages.insert(beta.coordinate.clone(), beta);
    packages.insert(json.coordinate.clone(), json);
    let plan = build(&Graph { root, packages }, false).expect("build qualified");
    assert_eq!(plan.module.tables.len(), 2);
    let asym = format!("sx$impl${jns}$json$Decoder${ans}$alpha$Parser$parse");
    let bsym = format!("sx$impl${jns}$json$Decoder${bns}$beta$Parser$parse");
    for sym in [&asym, &bsym] {
        assert!(
            plan.dynamics[0]
                .1
                .functions
                .iter()
                .any(|f| f.symbol == *sym && f.linkage == Linkage::Exported)
        );
        assert!(
            plan.module
                .externals
                .iter()
                .any(|e| e.symbol == *sym && e.linkage == Linkage::Dynamic(stem.clone()))
        );
    }
    check(&plan.stem, &plan.module, false);
    check(&stem, &plan.dynamics[0].1, true);
}
