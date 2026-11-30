use crate::Fault;
use simplex_ir::Module;

pub(crate) const COUNT: &str = "sx$rt$count";
pub(crate) const SPAN: &str = "sx$rt$span";
pub(crate) const LOAD: &str = "sx$rt$load";
pub(crate) const FILE: &str = "sx$rt$file";
pub(crate) const OPEN: &str = "sx$rt$open";
pub(crate) const PATH: &str = "sx$rt$path";
pub(crate) const LIMIT: i64 = 4096;
pub(crate) const READ: &str = "sx$rt$read";
pub(crate) const WRITE: &str = "sx$rt$write";
pub(crate) const CLOSE: &str = "sx$rt$close";
pub(crate) const ARGC: &str = "sx$rt$argc";
pub(crate) const ARGV: &str = "sx$rt$argv";
pub(crate) const ENVP: &str = "sx$rt$envp";
pub(crate) const INFO: &str = "sx$rt$info";

pub(crate) fn names() -> [&'static str; 8] {
    [COUNT, SPAN, LOAD, FILE, OPEN, READ, WRITE, CLOSE]
}

pub(crate) fn native(symbol: &str) -> bool {
    names().contains(&symbol)
}

pub(crate) fn wanted(module: &Module) -> bool {
    module.externals.iter().any(|ext| native(&ext.symbol))
}

pub(crate) fn guard(module: &Module) -> Result<(), Fault> {
    if module.shared && wanted(module) {
        return Err(Fault::Unsupported(
            "host runtime requires a process".to_owned(),
        ));
    }
    Ok(())
}
