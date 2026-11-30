mod list;
mod unify;

pub use unify::{unbound, unify};

use crate::front::numeric::encode;
use crate::front::types::Map;
use crate::front::world::Claim;
use crate::layout::{Mangle, Type};
use crate::lower::coerce::load;
use crate::lower::frame::Frame;
use crate::tree::Expression;
use simplex::Code;
use simplex::tree as syntax;
use std::collections::BTreeSet;

impl<'b, 'a> Frame<'b, 'a> {
    pub fn route(
        &mut self,
        base: &syntax::Expression,
        field: &str,
        call: (&[syntax::Spec], &[syntax::Expression]),
        pos: (usize, usize),
    ) -> (Expression, Type) {
        if let syntax::Expression::Word { text, .. } = base
            && self.lookup(text).is_none()
            && let Some((leaf, linked)) = self
                .engine
                .world
                .imports
                .get(&(self.stem.clone(), text.clone()))
                .cloned()
        {
            return self.modulecall((&leaf, linked), field, call, pos);
        }
        self.method(base, field, call.1, pos)
    }

    fn modulecall(
        &mut self,
        target: (&str, bool),
        field: &str,
        call: (&[syntax::Spec], &[syntax::Expression]),
        pos: (usize, usize),
    ) -> (Expression, Type) {
        let (leaf, linked) = target;
        if linked {
            let sym = self.engine.symbol(leaf, field);
            if let Some(imp) = self.engine.imports.get(&sym).cloned() {
                let args = self.arguments(call.1, &imp.inputs);
                return (
                    Expression::Call {
                        symbol: sym,
                        arguments: args,
                        kind: imp.output.clone(),
                    },
                    imp.output,
                );
            }
        }
        self.direct(leaf, field, call, pos)
    }

    fn method(
        &mut self,
        base: &syntax::Expression,
        field: &str,
        args: &[syntax::Expression],
        pos: (usize, usize),
    ) -> (Expression, Type) {
        let (recv, rkind) = self.place(base);
        let (peeled, ptype) = load(recv.clone(), rkind.clone());
        if let Type::Trait(cname) = &ptype {
            return self.dynamic(peeled, cname, field, args);
        }
        let raw = encode(&ptype);
        let (owner, sname, gargs) = self
            .engine
            .typing
            .owner(&raw)
            .cloned()
            .unwrap_or_else(|| (self.stem.clone(), raw, Vec::new()));
        let Some(claim) = self.locate(&owner, &sname, field, pos) else {
            let mut full = vec![recv];
            full.extend(args.iter().map(|a| self.expr(a, None).0));
            let sym = self.engine.symbol(&owner, field);
            return (
                Expression::Call {
                    symbol: sym,
                    arguments: full,
                    kind: Type::Unsigned(8),
                },
                Type::Unsigned(8),
            );
        };
        if claim.linked {
            let (msym, ins, ret) = self.engine.importmethod(&claim, &gargs, field);
            let receiver = self.receiver(base, recv, peeled, (&rkind, ins.first()));
            let expected: Vec<Type> = ins.iter().skip(1).map(|(_, t)| t.clone()).collect();
            let mut full = vec![receiver];
            full.extend(self.arguments(args, &expected));
            return (
                Expression::Call {
                    symbol: msym,
                    arguments: full,
                    kind: ret.clone(),
                },
                ret,
            );
        }
        let tsym = self.engine.table(&claim, &gargs);
        let msym = Mangle::method(&tsym, field);
        let info = self
            .engine
            .routines
            .iter()
            .find(|r| r.symbol == msym)
            .map(|r| (r.inputs.clone(), r.output.clone(), r.asynchronous));
        let (ins, out, asynchronous) = info.unwrap_or((Vec::new(), Type::Void, false));
        let receiver = self.receiver(base, recv, peeled, (&rkind, ins.first()));
        let expected: Vec<Type> = ins.iter().skip(1).map(|(_, t)| t.clone()).collect();
        let mut full = vec![receiver];
        full.extend(self.arguments(args, &expected));
        let ret = match asynchronous {
            true => Type::Fiber(Box::new(out)),
            false => out,
        };
        (
            Expression::Call {
                symbol: msym,
                arguments: full,
                kind: ret.clone(),
            },
            ret,
        )
    }

    fn locate(
        &mut self,
        owner: &str,
        subject: &str,
        field: &str,
        pos: (usize, usize),
    ) -> Option<Claim> {
        let world = self.engine.world;
        let provides = |c: &Claim| {
            c.methods.contains_key(field)
                || world
                    .interfaces
                    .get(&c.target)
                    .is_some_and(|i| i.methods.iter().any(|m| m.name == field))
        };
        let mut exact = Vec::new();
        let mut targets = BTreeSet::new();
        for c in &world.claims {
            let (sowner, sraw) = world.subject(c);
            if sowner == owner && sraw == subject && provides(c) {
                targets.insert((c.target.clone(), format!("{:?}", c.arguments)));
                exact.push(c.clone());
            }
        }
        if targets.len() >= 2 {
            self.engine.record(Code::Conformance, pos);
            return exact.into_iter().next();
        }
        if let Some(first) = exact.into_iter().next() {
            return Some(first);
        }
        let mut fallback = Vec::new();
        let mut seen = BTreeSet::new();
        for c in &world.claims {
            let (_, sraw) = world.subject(c);
            if sraw == subject && provides(c) {
                seen.insert((c.target.clone(), format!("{:?}", c.arguments)));
                fallback.push(c.clone());
            }
        }
        if seen.len() >= 2 {
            self.engine.record(Code::Conformance, pos);
        }
        fallback.into_iter().next()
    }

    fn receiver(
        &mut self,
        base: &syntax::Expression,
        recv: Expression,
        peeled: Expression,
        kinds: (&Type, Option<&(String, Type)>),
    ) -> Expression {
        match kinds.1 {
            Some((_, Type::Pointer(inner))) => match kinds.0 {
                Type::Pointer(_) => recv,
                _ => Expression::Borrow {
                    mutable: true,
                    target: Box::new(recv),
                    kind: Type::Pointer(inner.clone()),
                },
            },
            _ => {
                if let syntax::Expression::Word { text, .. } = base {
                    self.consume(text);
                }
                peeled
            }
        }
    }

    fn dynamic(
        &mut self,
        receiver: Expression,
        cname: &str,
        field: &str,
        args: &[syntax::Expression],
    ) -> (Expression, Type) {
        let base = cname.strip_prefix("var$").unwrap_or(cname);
        let facet = self.engine.typing.traits.get(cname).cloned();
        let world = self.engine.world;
        let found = match &facet {
            Some(info) => world
                .interfaces
                .get(&(info.owner.clone(), info.name.clone()))
                .map(|c| (info.owner.clone(), c.clone(), info.arguments.clone())),
            None => world
                .interfaces
                .iter()
                .find(|((m, n), _)| world.traitname(m, n) == base || n == base)
                .map(|((m, _), c)| (m.clone(), c.clone(), Vec::new())),
        };
        let Some((imod, contract, targs)) = found else {
            let lowered = args.iter().map(|a| self.expr(a, None).0).collect();
            return (
                Expression::Virtual {
                    receiver: Box::new(receiver),
                    slot: 0,
                    arguments: lowered,
                    kind: Type::Unsigned(8),
                },
                Type::Unsigned(8),
            );
        };
        let slot = contract
            .methods
            .iter()
            .position(|m| m.name == field)
            .unwrap_or(0);
        let req = &contract.methods[slot];
        let mut subst = Map::new();
        subst.insert(String::from("Self"), Type::Trait(cname.to_owned()));
        for (g, arg) in contract.generics.iter().zip(&targs) {
            subst.insert(g.name.clone(), arg.clone());
        }
        let skip = usize::from(req.inputs.first().is_some_and(|p| p.name == "self"));
        let expected: Vec<Type> = req
            .inputs
            .iter()
            .skip(skip)
            .map(|p| {
                self.engine
                    .typing
                    .optional(&imod, p.annotation.as_ref(), &subst)
            })
            .collect();
        let lowered = self.arguments(args, &expected);
        let raw = self
            .engine
            .typing
            .optional(&imod, req.output.as_ref(), &subst);
        let out = match req.asynchronous {
            true => Type::Fiber(Box::new(raw)),
            false => raw,
        };
        (
            Expression::Virtual {
                receiver: Box::new(receiver),
                slot,
                arguments: lowered,
                kind: out.clone(),
            },
            out,
        )
    }
}
