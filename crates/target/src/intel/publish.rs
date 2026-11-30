use super::encode::Encoder;
use super::{Address, Condition, Label, Register, Width};
use crate::Fault;
use simplex_object::Relocation;

fn call(enc: &mut Encoder, number: i64) {
    enc.constant(Register::Rax, number);
    enc.kernel();
}

fn create(enc: &mut Encoder, fail: Label) {
    let step = enc.fresh();
    enc.copy(Register::R8, Register::Rdi);
    enc.copy(Register::R9, Register::Rsi);
    enc.address(Register::Rdi, Address::new(Register::R9, 1));
    enc.constant(Register::Rsi, 16);
    enc.constant(Register::Rdx, 0);
    call(enc, 318);
    enc.compare(Register::Rax, Register::Rsi);
    enc.branch(Condition::Distinct, fail);
    enc.bind(step);
    enc.load(Register::Rcx, Address::new(Register::Rdi, 0), Width::Byte);
    enc.constant(Register::Rdx, 15);
    enc.mask(Register::Rcx, Register::Rdx);
    enc.adjust(Register::Rcx, 65);
    enc.store(Address::new(Register::Rdi, 0), Register::Rcx, Width::Byte);
    enc.adjust(Register::Rdi, 1);
    enc.adjust(Register::Rax, -1);
    enc.branch(Condition::Distinct, step);
    enc.copy(Register::Rdi, Register::R8);
    enc.copy(Register::Rsi, Register::R9);
    enc.constant(Register::Rdx, 193);
    enc.constant(Register::R10, 0o600);
    call(enc, 257);
    enc.leave();
}

pub(crate) fn body() -> Result<(Vec<u8>, Vec<Relocation>), Fault> {
    let mut enc = Encoder::new();
    let stage = enc.fresh();
    let discard = enc.fresh();
    let error = enc.fresh();
    let mode = enc.fresh();
    enc.test(Register::Rdx);
    enc.branch(Condition::Equal, discard);
    enc.adjust(Register::Rdx, -1);
    enc.branch(Condition::Distinct, stage);
    enc.copy(Register::Rdx, Register::Rdi);
    enc.address(Register::R10, Address::new(Register::Rsi, 18));
    call(&mut enc, 264);
    enc.leave();
    enc.bind(discard);
    enc.constant(Register::Rdx, 0);
    call(&mut enc, 263);
    enc.leave();
    enc.bind(stage);
    enc.adjust(Register::Rdx, -1);
    enc.branch(Condition::Distinct, mode);
    create(&mut enc, error);
    enc.bind(mode);
    enc.constant(Register::Rsi, 0o755);
    call(&mut enc, 91);
    enc.leave();
    enc.bind(error);
    enc.constant(Register::Rax, -1);
    enc.leave();
    enc.finish()
}
