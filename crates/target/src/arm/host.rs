use super::{Condition, Encoder, Width};
use crate::Fault;
use crate::host;
use simplex_object::Relocation;

pub(crate) const ARGC: &str = "_sx$rt$argc";
pub(crate) const ARGV: &str = "_sx$rt$argv";
pub(crate) const PATH: &str = "_sx$rt$path";

pub(crate) fn capture(enc: &mut Encoder) {
    enc.constant(3, 0xffff_ffff);
    enc.bitand(4, 0, 3);
    enc.address(2, ARGC, false);
    enc.store(4, (2, 0), Width::Quad);
    enc.address(2, ARGV, false);
    enc.store(1, (2, 0), Width::Quad);
}

pub(crate) type Body = (String, Vec<u8>, Vec<Relocation>);

pub(crate) fn bodies() -> Result<Vec<Body>, Fault> {
    Ok(vec![
        done(host::COUNT, count())?,
        done(host::SPAN, span())?,
        done(host::LOAD, load())?,
        done(host::FILE, open())?,
        done(host::OPEN, openbuf())?,
        done(host::READ, wrap("_read"))?,
        done(host::WRITE, wrap("_write"))?,
        done(host::CLOSE, wrap("_close"))?,
    ])
}

fn done(name: &str, enc: Encoder) -> Result<Body, Fault> {
    let (bytes, relocations) = enc.finish()?;
    Ok((name.to_owned(), bytes, relocations))
}

fn count() -> Encoder {
    let mut enc = Encoder::new();
    enc.address(0, ARGC, false);
    enc.load(0, (0, 0), (Width::Quad, false));
    enc.leave();
    enc
}

fn span() -> Encoder {
    let mut enc = Encoder::new();
    let miss = enc.fresh();
    let done = enc.fresh();
    let next = enc.fresh();
    enc.copy(10, 0);
    seek(&mut enc);
    enc.zero(0, false, miss);
    enc.copy(1, 0);
    enc.constant(0, 0);
    enc.bind(next);
    enc.load(2, (1, 0), (Width::Byte, false));
    enc.zero(2, false, done);
    enc.displace(1, 1, 1);
    enc.displace(0, 0, 1);
    enc.jump(next);
    enc.bind(done);
    enc.leave();
    enc.bind(miss);
    enc.constant(0, u64::MAX);
    enc.leave();
    enc
}

fn load() -> Encoder {
    let mut enc = Encoder::new();
    let bad = enc.fresh();
    let next = enc.fresh();
    let sized = enc.fresh();
    let step = enc.fresh();
    let term = enc.fresh();
    enc.copy(11, 1);
    enc.copy(12, 2);
    enc.copy(10, 0);
    seek(&mut enc);
    enc.zero(0, false, bad);
    enc.copy(13, 0);
    enc.copy(1, 0);
    enc.constant(3, 0);
    enc.bind(next);
    enc.load(4, (1, 0), (Width::Byte, false));
    enc.zero(4, false, sized);
    enc.displace(1, 1, 1);
    enc.displace(3, 3, 1);
    enc.jump(next);
    enc.bind(sized);
    enc.compare(12, 3);
    enc.branch(Condition::Lower, bad);
    enc.copy(5, 3);
    enc.copy(6, 13);
    enc.copy(7, 11);
    enc.bind(step);
    enc.zero(5, false, term);
    enc.load(8, (6, 0), (Width::Byte, false));
    enc.store(8, (7, 0), Width::Byte);
    enc.displace(6, 6, 1);
    enc.displace(7, 7, 1);
    enc.displace(5, 5, -1);
    enc.jump(step);
    enc.bind(term);
    enc.store(31, (7, 0), Width::Byte);
    enc.copy(0, 3);
    enc.leave();
    enc.bind(bad);
    enc.constant(0, u64::MAX);
    enc.leave();
    enc
}

fn open() -> Encoder {
    let mut enc = Encoder::new();
    let writing = enc.fresh();
    let ready = enc.fresh();
    let bad = enc.fresh();
    enc.enter();
    enc.zero(0, false, bad);
    enc.displace(31, 31, -16);
    enc.store(0, (31, 0), Width::Quad);
    enc.store(1, (31, 8), Width::Quad);
    enc.load(1, (31, 8), (Width::Quad, false));
    enc.zero(1, true, writing);
    enc.constant(1, 0);
    enc.jump(ready);
    enc.bind(writing);
    enc.constant(1, 0x601);
    enc.bind(ready);
    enc.constant(2, 420);
    enc.load(0, (31, 0), (Width::Quad, false));
    enc.store(2, (31, 0), Width::Quad);
    enc.call("_open");
    nonneg(&mut enc);
    enc.exit();
    enc.bind(bad);
    enc.constant(0, u64::MAX);
    enc.exit();
    enc
}

fn openbuf() -> Encoder {
    let mut enc = Encoder::new();
    let fail = enc.fresh();
    let step = enc.fresh();
    let term = enc.fresh();
    enc.enter();
    enc.zero(0, false, fail);
    enc.zero(1, false, fail);
    enc.compare(1, 31);
    enc.branch(Condition::Less, fail);
    enc.copy(11, 2);
    enc.constant(3, host::LIMIT as u64);
    enc.compare(1, 3);
    enc.branch(Condition::Carry, fail);
    enc.copy(10, 1);
    enc.copy(9, 0);
    enc.address(12, PATH, false);
    enc.copy(13, 12);
    enc.bind(step);
    enc.zero(10, false, term);
    enc.load(14, (9, 0), (Width::Byte, false));
    enc.store(14, (13, 0), Width::Byte);
    enc.displace(9, 9, 1);
    enc.displace(13, 13, 1);
    enc.displace(10, 10, -1);
    enc.jump(step);
    enc.bind(term);
    enc.store(31, (13, 0), Width::Byte);
    enc.copy(0, 12);
    enc.copy(1, 11);
    enc.call("_sx$rt$file");
    enc.exit();
    enc.bind(fail);
    enc.constant(0, u64::MAX);
    enc.exit();
    enc
}

fn wrap(symbol: &str) -> Encoder {
    let mut enc = Encoder::new();
    enc.enter();
    enc.call(symbol);
    nonneg(&mut enc);
    enc.exit();
    enc
}

fn seek(enc: &mut Encoder) {
    let bad = enc.fresh();
    let done = enc.fresh();
    enc.address(2, ARGC, false);
    enc.load(3, (2, 0), (Width::Quad, false));
    enc.compare(10, 31);
    enc.branch(Condition::Less, bad);
    enc.compare(10, 3);
    enc.branch(Condition::Minimum, bad);
    enc.address(2, ARGV, false);
    enc.load(2, (2, 0), (Width::Quad, false));
    enc.constant(4, 8);
    enc.multiply(10, 10, 4);
    enc.add(2, 2, 10);
    enc.load(0, (2, 0), (Width::Quad, false));
    enc.zero(0, false, bad);
    enc.jump(done);
    enc.bind(bad);
    enc.constant(0, 0);
    enc.bind(done);
}

fn nonneg(enc: &mut Encoder) {
    let keep = enc.fresh();
    enc.compare(0, 31);
    enc.branch(Condition::Minimum, keep);
    enc.constant(0, u64::MAX);
    enc.bind(keep);
}
