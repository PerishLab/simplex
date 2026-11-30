mod emit;
mod relocate;

use simplex_target::Platform;
use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};

fn platform() -> Result<Platform, Box<dyn Error>> {
    let os = env::var("CARGO_CFG_TARGET_OS")?;
    let arch = env::var("CARGO_CFG_TARGET_ARCH")?;
    let width = env::var("CARGO_CFG_TARGET_POINTER_WIDTH")?;
    match (os.as_str(), arch.as_str(), width.as_str()) {
        ("linux", "x86_64", "64") => Ok(Platform::Linux),
        ("windows", "x86_64", "64") => Ok(Platform::Windows),
        ("macos", "aarch64", "64") => Ok(Platform::Apple),
        _ => Err(format!("unsupported scanner target {os}/{arch} ({width}-bit pointers)").into()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let platform = platform()?;
    let sources = Path::new("../../compiler");
    println!("cargo::rerun-if-changed={}", sources.display());
    let mut module = simplex_hir::translate("app", &sources.join("scan.sx"), true)?;
    simplex_ir::prepare(&mut module)?;
    let artifact = simplex_target::compile(platform, "scan", &module)?;
    let path = PathBuf::from(env::var("OUT_DIR")?).join("scan.o");
    std::fs::write(&path, emit::encode(&artifact)?)?;
    println!("cargo::rustc-link-arg-bin=simplex={}", path.display());
    Ok(())
}
