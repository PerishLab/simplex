use super::encode::Encoder;
use super::link::{Catalog, Linker};
use super::{Address, Condition, Flavor, Label, Register, Width};
use crate::Fault;
use crate::host::{self, ARGC, ARGV, ENVP, INFO};
use simplex_ir::Module;

pub(crate) fn claim(catalog: &mut Catalog, module: &Module) {
    if !host::wanted(module) {
        return;
    }
    for name in host::names() {
        catalog.defined.insert((*name).to_owned());
    }
}

pub(crate) fn imports(catalog: &mut Catalog) {
    catalog.mapped.insert(
        "__getmainargs".to_owned(),
        ("__getmainargs".to_owned(), "msvcrt.dll".to_owned()),
    );
    let library = "ucrtbase.dll";
    for name in ["_open", "_read", "_write", "_close"] {
        catalog
            .mapped
            .insert(name.to_owned(), (name.to_owned(), library.to_owned()));
    }
}

pub(crate) fn reserve(linker: &mut Linker, flavor: Flavor) {
    linker.reserve(ARGC, 8);
    linker.reserve(ARGV, 8);
    if flavor == Flavor::Windows {
        linker.reserve(ENVP, 8);
        linker.reserve(INFO, 8);
    }
    linker.reserve(host::PATH, host::LIMIT as usize);
}

pub(crate) fn capture(enc: &mut Encoder) {
    enc.load(Register::Rax, Address::new(Register::Rsp, 0), Width::Quad);
    enc.symbol(Register::Rcx, ARGC);
    enc.store(Address::new(Register::Rcx, 0), Register::Rax, Width::Quad);
    enc.address(Register::Rax, Address::new(Register::Rsp, 8));
    enc.symbol(Register::Rcx, ARGV);
    enc.store(Address::new(Register::Rcx, 0), Register::Rax, Width::Quad);
}

pub(crate) fn prelude(enc: &mut Encoder) {
    let keep = enc.fresh();
    enc.symbol(Register::Rcx, ARGC);
    enc.symbol(Register::Rdx, ARGV);
    enc.symbol(Register::R8, ENVP);
    enc.constant(Register::R9, 0);
    enc.symbol(Register::Rax, INFO);
    enc.store(Address::new(Register::Rsp, 32), Register::Rax, Width::Quad);
    enc.call("__getmainargs");
    enc.widen(Register::Rax, Register::Rax, Width::Double);
    enc.test(Register::Rax);
    enc.branch(Condition::Positive, keep);
    enc.symbol(Register::Rcx, ARGC);
    enc.constant(Register::Rax, 0);
    enc.store(Address::new(Register::Rcx, 0), Register::Rax, Width::Quad);
    enc.bind(keep);
}

pub(crate) fn install(linker: &mut Linker, flavor: Flavor) -> Result<(), Fault> {
    linker.append(host::COUNT, false, count()?);
    linker.append(host::SPAN, false, span(flavor)?);
    linker.append(host::LOAD, false, load(flavor)?);
    linker.append(host::FILE, false, file(flavor)?);
    linker.append(host::OPEN, false, openbuf(flavor)?);
    linker.append(host::READ, false, read(flavor)?);
    linker.append(host::WRITE, false, write(flavor)?);
    linker.append(host::CLOSE, false, close(flavor)?);
    Ok(())
}

fn count() -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    enc.symbol(Register::Rcx, ARGC);
    enc.load(Register::Rax, Address::new(Register::Rcx, 0), Width::Quad);
    enc.leave();
    enc.finish()
}

fn span(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    let miss = enc.fresh();
    adopt(&mut enc, flavor);
    pointer(&mut enc);
    enc.test(Register::Rax);
    enc.branch(Condition::Equal, miss);
    length(&mut enc);
    enc.leave();
    enc.bind(miss);
    enc.constant(Register::Rax, -1);
    enc.leave();
    enc.finish()
}

fn load(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    let bad = enc.fresh();
    let step = enc.fresh();
    let term = enc.fresh();
    accept(&mut enc, flavor);
    pointer(&mut enc);
    enc.test(Register::Rax);
    enc.branch(Condition::Equal, bad);
    enc.copy(Register::R11, Register::Rax);
    length(&mut enc);
    enc.compare(Register::R8, Register::Rax);
    enc.branch(Condition::Under, bad);
    enc.copy(Register::Rdx, Register::Rax);
    enc.copy(Register::Rcx, Register::R11);
    enc.bind(step);
    enc.test(Register::Rdx);
    enc.branch(Condition::Equal, term);
    enc.load(Register::R11, Address::new(Register::Rcx, 0), Width::Byte);
    enc.store(Address::new(Register::R9, 0), Register::R11, Width::Byte);
    enc.adjust(Register::Rcx, 1);
    enc.adjust(Register::R9, 1);
    enc.adjust(Register::Rdx, -1);
    enc.jump(step);
    enc.bind(term);
    enc.constant(Register::R11, 0);
    enc.store(Address::new(Register::R9, 0), Register::R11, Width::Byte);
    enc.leave();
    enc.bind(bad);
    enc.constant(Register::Rax, -1);
    enc.leave();
    enc.finish()
}

fn file(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    match flavor {
        Flavor::Linux => linuxfile(),
        Flavor::Windows => windowsfile(),
    }
}

fn openbuf(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    let fail = enc.fresh();
    let step = enc.fresh();
    let term = enc.fresh();
    let (path, count, kind, align) = match flavor {
        Flavor::Linux => (Register::Rdi, Register::Rsi, Register::Rdx, 8),
        Flavor::Windows => (Register::Rcx, Register::Rdx, Register::R8, 40),
    };
    enc.adjust(Register::Rsp, -align);
    enc.test(path);
    enc.branch(Condition::Equal, fail);
    enc.test(count);
    enc.branch(Condition::Equal, fail);
    enc.branch(Condition::Sign, fail);
    enc.constant(Register::Rax, host::LIMIT);
    enc.compare(count, Register::Rax);
    enc.branch(Condition::Over, fail);
    enc.copy(Register::R11, kind);
    enc.copy(Register::R10, count);
    enc.copy(Register::Rcx, path);
    enc.symbol(Register::R9, host::PATH);
    enc.bind(step);
    enc.test(Register::R10);
    enc.branch(Condition::Equal, term);
    enc.load(Register::Rax, Address::new(Register::Rcx, 0), Width::Byte);
    enc.store(Address::new(Register::R9, 0), Register::Rax, Width::Byte);
    enc.adjust(Register::Rcx, 1);
    enc.adjust(Register::R9, 1);
    enc.adjust(Register::R10, -1);
    enc.jump(step);
    enc.bind(term);
    enc.constant(Register::Rax, 0);
    enc.store(Address::new(Register::R9, 0), Register::Rax, Width::Byte);
    enc.symbol(path, host::PATH);
    enc.copy(count, Register::R11);
    enc.call(host::FILE);
    enc.adjust(Register::Rsp, align);
    enc.leave();
    enc.bind(fail);
    enc.adjust(Register::Rsp, align);
    enc.constant(Register::Rax, -1);
    enc.leave();
    enc.finish()
}

fn read(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    transfer(flavor, 0, "_read")
}

fn write(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    transfer(flavor, 1, "_write")
}

fn close(flavor: Flavor) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    transfer(flavor, 3, "_close")
}

fn transfer(
    flavor: Flavor,
    number: i64,
    symbol: &str,
) -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    match flavor {
        Flavor::Linux => {
            enc.constant(Register::Rax, number);
            enc.kernel();
        }
        Flavor::Windows => {
            let bad = enc.fresh();
            let done = enc.fresh();
            enc.test(Register::Rcx);
            enc.branch(Condition::Sign, bad);
            enc.adjust(Register::Rsp, -40);
            enc.call(symbol);
            enc.widen(Register::Rax, Register::Rax, Width::Double);
            enc.adjust(Register::Rsp, 40);
            enc.jump(done);
            enc.bind(bad);
            enc.constant(Register::Rax, -1);
            enc.bind(done);
        }
    }
    settle(&mut enc);
    enc.finish()
}

fn linuxfile() -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    let fail = enc.fresh();
    let executable = enc.fresh();
    let directory = enc.fresh();
    let write = enc.fresh();
    let ready = enc.fresh();
    let done = enc.fresh();
    enc.test(Register::Rdi);
    enc.branch(Condition::Equal, fail);
    enc.copy(Register::R10, Register::Rdi);
    enc.constant(Register::Rax, 2);
    enc.compare(Register::Rsi, Register::Rax);
    enc.branch(Condition::Equal, executable);
    enc.constant(Register::Rax, 3);
    enc.compare(Register::Rsi, Register::Rax);
    enc.branch(Condition::Equal, directory);
    enc.test(Register::Rsi);
    enc.branch(Condition::Distinct, write);
    enc.constant(Register::Rdx, 0);
    enc.constant(Register::R8, 0);
    enc.jump(ready);
    enc.bind(write);
    enc.constant(Register::Rdx, 577);
    enc.constant(Register::R8, 420);
    enc.bind(ready);
    enc.copy(Register::Rsi, Register::R10);
    enc.copy(Register::R10, Register::R8);
    enc.constant(Register::Rdi, -100);
    enc.constant(Register::Rax, 257);
    enc.kernel();
    enc.test(Register::Rax);
    enc.branch(Condition::Positive, done);
    enc.bind(fail);
    enc.constant(Register::Rax, -1);
    enc.bind(done);
    enc.leave();
    enc.bind(executable);
    replace(&mut enc, fail);
    enc.bind(directory);
    enc.constant(Register::Rdx, 0x210000);
    enc.constant(Register::R8, 0);
    enc.jump(ready);
    enc.finish()
}

fn replace(enc: &mut Encoder, fail: Label) {
    let create = enc.fresh();
    enc.copy(Register::Rsi, Register::Rdi);
    enc.constant(Register::Rdi, -100);
    enc.constant(Register::Rdx, 0);
    enc.constant(Register::Rax, 263);
    enc.kernel();
    enc.test(Register::Rax);
    enc.branch(Condition::Positive, create);
    enc.constant(Register::Rcx, -2);
    enc.compare(Register::Rax, Register::Rcx);
    enc.branch(Condition::Distinct, fail);
    enc.bind(create);
    enc.constant(Register::Rdx, 193);
    enc.constant(Register::R10, 0o600);
    enc.constant(Register::Rax, 257);
    enc.kernel();
    enc.test(Register::Rax);
    enc.branch(Condition::Sign, fail);
    permissions(enc, fail);
}

fn permissions(enc: &mut Encoder, fail: Label) {
    let close = enc.fresh();
    enc.copy(Register::Rdi, Register::Rax);
    enc.constant(Register::Rsi, 0o755);
    enc.constant(Register::Rax, 91);
    enc.kernel();
    enc.test(Register::Rax);
    enc.branch(Condition::Sign, close);
    enc.copy(Register::Rax, Register::Rdi);
    enc.leave();
    enc.bind(close);
    enc.constant(Register::Rax, 3);
    enc.kernel();
    enc.jump(fail);
}

fn windowsfile() -> Result<(Vec<u8>, Vec<simplex_object::Relocation>), Fault> {
    let mut enc = Encoder::new();
    let fail = enc.fresh();
    let write = enc.fresh();
    let ready = enc.fresh();
    let done = enc.fresh();
    enc.test(Register::Rcx);
    enc.branch(Condition::Equal, fail);
    enc.test(Register::Rdx);
    enc.branch(Condition::Distinct, write);
    enc.constant(Register::Rdx, 0x8000);
    enc.jump(ready);
    enc.bind(write);
    enc.constant(Register::Rdx, 0x8301);
    enc.bind(ready);
    enc.constant(Register::R8, 0x180);
    enc.adjust(Register::Rsp, -40);
    enc.call("_open");
    enc.widen(Register::Rax, Register::Rax, Width::Double);
    enc.adjust(Register::Rsp, 40);
    enc.test(Register::Rax);
    enc.branch(Condition::Positive, done);
    enc.bind(fail);
    enc.constant(Register::Rax, -1);
    enc.bind(done);
    enc.leave();
    enc.finish()
}

fn adopt(enc: &mut Encoder, flavor: Flavor) {
    let source = match flavor {
        Flavor::Linux => Register::Rdi,
        Flavor::Windows => Register::Rcx,
    };
    enc.copy(Register::R10, source);
}

fn accept(enc: &mut Encoder, flavor: Flavor) {
    match flavor {
        Flavor::Linux => {
            enc.copy(Register::R10, Register::Rdi);
            enc.copy(Register::R9, Register::Rsi);
            enc.copy(Register::R8, Register::Rdx);
        }
        Flavor::Windows => {
            enc.copy(Register::R10, Register::Rcx);
            enc.copy(Register::R9, Register::Rdx);
        }
    }
}

fn pointer(enc: &mut Encoder) {
    let bad = enc.fresh();
    let done = enc.fresh();
    enc.symbol(Register::Rcx, ARGC);
    enc.load(Register::Rax, Address::new(Register::Rcx, 0), Width::Quad);
    enc.test(Register::R10);
    enc.branch(Condition::Sign, bad);
    enc.compare(Register::R10, Register::Rax);
    enc.branch(Condition::Over, bad);
    enc.symbol(Register::Rcx, ARGV);
    enc.load(Register::Rax, Address::new(Register::Rcx, 0), Width::Quad);
    enc.displace(true, Register::R10, 3);
    enc.add(Register::Rax, Register::R10);
    enc.load(Register::Rax, Address::new(Register::Rax, 0), Width::Quad);
    enc.test(Register::Rax);
    enc.branch(Condition::Equal, bad);
    enc.jump(done);
    enc.bind(bad);
    enc.constant(Register::Rax, 0);
    enc.bind(done);
}

fn length(enc: &mut Encoder) {
    let next = enc.fresh();
    let done = enc.fresh();
    enc.copy(Register::Rcx, Register::Rax);
    enc.constant(Register::Rax, 0);
    enc.bind(next);
    enc.load(Register::Rdx, Address::new(Register::Rcx, 0), Width::Byte);
    enc.test(Register::Rdx);
    enc.branch(Condition::Equal, done);
    enc.adjust(Register::Rcx, 1);
    enc.adjust(Register::Rax, 1);
    enc.jump(next);
    enc.bind(done);
}

fn settle(enc: &mut Encoder) {
    let keep = enc.fresh();
    enc.test(Register::Rax);
    enc.branch(Condition::Positive, keep);
    enc.constant(Register::Rax, -1);
    enc.bind(keep);
    enc.leave();
}
