use super::support::{asset, check, node, write};
use simplex_hir::{Graph, Mangle, build};
use simplex_package::Coordinate;
use std::collections::BTreeMap;
use tempfile::tempdir;

#[test]
fn staticlink() {
    let scratch = tempdir().expect("tempdir");
    let coredir = scratch.path().join("core");
    let appdir = scratch.path().join("app");
    asset(&coredir, "assets/banner.bin", b"core-asset");
    asset(&appdir, "assets/banner.bin", b"app-asset!");
    write(&coredir, "util.sx", "pub fn bias() -> i64 {\n    11\n}\n");
    write(
        &coredir,
        "core.sx",
        concat!(
            "import util\n\n",
            "pub const banner = embed(\"assets/banner.bin\")\n\n",
            "pub interface Drop {\n    fn drop(self: &var Self)\n}\n\n",
            "pub interface Metric {\n    fn score(self: &Self) -> i64\n}\n\n",
            "pub struct Boxed<T> {\n    pub value: T\n}\n\n",
            "pub enum Outcome {\n    empty\n    ready(i64)\n}\n\n",
            "pub struct Guard {\n    pub code: i64\n}\n\n",
            "Guard : Drop {\n    fn drop(self: &var Guard) {\n        self.code = 0\n    }\n}\n\n",
            "Guard : Metric {\n    fn score(self: &Guard) -> i64 {\n        self.code + util.bias()\n    }\n}\n\n",
            "pub fn unpack<T>(item: Boxed<T>) -> T {\n    item.value\n}\n\n",
            "pub fn stride(base: i64, comptime step: i64) -> i64 {\n    base + step\n}\n\n",
            "pub fn measure(target: &Metric) -> i64 {\n    target.score()\n}\n\n",
            "pub fn load() -> u8 {\n    embed(\"assets/banner.bin\")[5]\n}\n\n",
            "pub async fn compute(seed: i64) -> Outcome {\n",
            "    yield()\n",
            "    Outcome.ready(seed + util.bias())\n",
            "}\n",
        ),
    );
    write(&appdir, "util.sx", "pub fn bias() -> i64 {\n    100\n}\n");
    write(
        &appdir,
        "main.sx",
        concat!(
            "import core.core\n",
            "import util\n\n",
            "const local = embed(\"assets/banner.bin\")\n\n",
            "pub async fn main() -> i64 {\n",
            "    let guard = core.Guard { code: 7 }\n",
            "    let boxed = core.Boxed { value: core.stride(5, 8) }\n",
            "    let got = core.unpack(boxed) + core.measure(&guard) + util.bias()\n",
            "    let byte = core.load().into<usize>()\n",
            "    let outcome = core.compute(got).await\n",
            "    let extra = (core.banner.len() + byte + local.len()).as<i64>()\n",
            "    switch outcome {\n",
            "        core.Outcome.empty => 0\n",
            "        core.Outcome.ready(total) => total + extra + guard.code - guard.code\n",
            "    }\n",
            "}\n",
        ),
    );
    let corecoord = Coordinate::parse("perish/core/1.2.3/stable").unwrap();
    let appcoord = Coordinate::parse("perish/app/0.1.0/stable").unwrap();
    let corepkg = node("perish/core/1.2.3/stable", &coredir, &[]);
    let root = node(
        "perish/app/0.1.0/stable",
        &appdir,
        &[("core", "perish/core/1.2.3/stable")],
    );
    let mut packages = BTreeMap::new();
    packages.insert(corepkg.coordinate.clone(), corepkg);
    let plan = build(&Graph { root, packages }, false).expect("build static");
    assert_eq!(plan.namespace, appcoord.namespace());
    assert_eq!(plan.stem, "app");
    assert!(plan.dynamics.is_empty());
    let expected = Mangle::symbol(&appcoord.namespace(), "main", "main");
    assert_eq!(plan.module.entry.as_deref(), Some(expected.as_str()));
    assert!(plan.module.assets.iter().any(|a| a.bytes == b"core-asset"));
    assert!(plan.module.assets.iter().any(|a| a.bytes == b"app-asset!"));
    let symbols: Vec<&str> = plan
        .module
        .functions
        .iter()
        .map(|f| f.symbol.as_str())
        .collect();
    let corens = corecoord.namespace();
    let appns = appcoord.namespace();
    assert!(symbols.contains(&Mangle::symbol(&corens, "core", "unpack$i64").as_str()));
    assert!(symbols.contains(&Mangle::symbol(&corens, "core", "stride$8").as_str()));
    assert!(symbols.contains(&Mangle::symbol(&corens, "util", "bias").as_str()));
    assert!(symbols.contains(&Mangle::symbol(&appns, "util", "bias").as_str()));
    check(&plan.stem, &plan.module, false);
}
