mod check;
mod env;

use self::check::verifybody;
use crate::front::types::Facet;
use crate::layout::{Mangle, Type};
use crate::lower::capture::captures;
use crate::lower::frame::Frame;
use crate::tree::{Expression, Routine, Table};
use simplex::Code;
use simplex::tree as syntax;

pub fn peel(mut expr: &syntax::Expression) -> &syntax::Expression {
    while let syntax::Expression::Group(inner) = expr {
        expr = inner;
    }
    expr
}

impl<'b, 'a> Frame<'b, 'a> {
    pub fn sam(
        &mut self,
        origin: (Option<bool>, (usize, usize)),
        node: &syntax::Expression,
        cname: &str,
    ) -> (Expression, Type) {
        let tkind = Type::Trait(cname.to_owned());
        let syntax::Expression::Function {
            asynchronous,
            inputs,
            output,
            body,
            ..
        } = node
        else {
            return (Expression::Void, tkind);
        };
        let pos = match origin.1.0 > 0 {
            true => origin.1,
            false => inputs.first().map_or((1, 1), |p| (p.line, p.column)),
        };
        let Some((facet, contract)) = self.contract(cname) else {
            self.engine.record(Code::Conformance, pos);
            return (Expression::Void, tkind);
        };
        if contract.methods.len() != 1 || facet.arguments.len() != contract.generics.len() {
            self.engine.record(Code::Conformance, pos);
            return (Expression::Void, tkind);
        }
        let req = &contract.methods[0];
        self.verify(&facet, req, (*asynchronous, inputs.len()), (origin.0, pos));
        let (cparams, ret) =
            self.signature(&facet, &contract, (inputs, output.as_ref(), pos), cname);
        let outer = self.visible();
        let caps = captures(self.engine, &outer, node);
        let allow = facet.mutable && origin.0 != Some(false);
        for (name, mutated) in &caps {
            if *mutated && (!allow || outer.get(name).is_some_and(|(_, w)| !*w)) {
                self.engine.record(Code::Mutable, pos);
            }
        }
        let raw = self.engine.fresh("sam");
        let id = raw.trim_start_matches('$').to_owned();
        let local = format!("$env${id}");
        let (ns, module) = self.engine.coords(&self.stem);
        let (ns, module) = (ns.to_owned(), module.to_owned());
        let tsym = format!("sx$vt$sam${ns}${module}${id}");
        let msym = Mangle::method(&tsym, &req.name);
        let mut plan = self.environment(&id, &local, (&outer, &caps), pos);
        let mut sframe = Frame::with(
            self.engine,
            &self.stem,
            (ret.clone(), self.subst.clone()),
            self.constants.clone(),
        );
        sframe.declare("$env", plan.pkind.clone());
        for (lname, lkind) in &plan.locals {
            sframe.declare(lname, lkind.clone());
        }
        sframe.indirect = plan.indirect;
        let (mut stmts, inferred) = sframe.function(&cparams, body);
        if (req.output.is_some() || output.is_some()) && !verifybody(&stmts, &inferred, &ret) {
            self.engine.record(Code::Coercion, pos);
        }
        let chosen = match (req.output.is_some(), &ret) {
            (false, _) => Type::Void,
            (true, Type::Void) => inferred,
            (true, _) => ret,
        };
        plan.prologue.append(&mut stmts);
        let mut rinputs = vec![(String::from("$env"), plan.pkind.clone())];
        rinputs.extend(cparams);
        self.engine.routines.push(Routine {
            symbol: msym.clone(),
            exported: false,
            asynchronous: *asynchronous,
            inputs: rinputs,
            output: chosen,
            body: plan.prologue,
        });
        self.engine.tables.insert(
            tsym.clone(),
            Table {
                symbol: tsym.clone(),
                subject: plan.subject,
                contract: facet.name,
                methods: vec![msym],
            },
        );
        let ptr = Expression::Borrow {
            mutable: facet.mutable,
            target: Box::new(Expression::Local(local, plan.ekind)),
            kind: plan.pkind,
        };
        (
            Expression::Block {
                body: vec![plan.setup],
                tail: Some(Box::new(Expression::Coerce {
                    value: Box::new(ptr),
                    table: tsym,
                    kind: tkind.clone(),
                })),
                kind: tkind.clone(),
            },
            tkind,
        )
    }

    fn verify(
        &mut self,
        facet: &Facet,
        req: &syntax::Requirement,
        shape: (bool, usize),
        origin: (Option<bool>, (usize, usize)),
    ) {
        let (asynchronous, arity) = shape;
        let (borrowed, pos) = origin;
        let recv = req.inputs.first().is_some_and(|p| p.name == "self");
        let need = recv
            && matches!(
                req.inputs[0].annotation,
                Some(syntax::Spec::Borrow { mutable: true, .. })
            );
        if need && !facet.mutable {
            self.engine.record(Code::Mutable, pos);
        }
        if facet.mutable && borrowed == Some(false) {
            self.engine.record(Code::Mutable, pos);
        }
        if asynchronous != req.asynchronous {
            self.engine.record(Code::Mismatch, pos);
        }
        if arity != req.inputs.len() - usize::from(recv) {
            self.engine.record(Code::Conformance, pos);
        }
    }

    fn contract(&self, cname: &str) -> Option<(Facet, syntax::Contract)> {
        let base = cname.strip_prefix("var$").unwrap_or(cname);
        if let Some(info) = self.engine.typing.traits.get(cname).cloned() {
            let def = self
                .engine
                .world
                .interfaces
                .get(&(info.owner.clone(), info.name.clone()))?
                .clone();
            return Some((info, def));
        }
        let world = self.engine.world;
        let ((m, n), def) = world
            .interfaces
            .iter()
            .find(|((m, n), _)| world.traitname(m, n) == base || n == base)?;
        Some((
            Facet {
                owner: m.clone(),
                name: n.clone(),
                arguments: Vec::new(),
                shapes: Vec::new(),
                mutable: cname.starts_with("var$"),
            },
            def.clone(),
        ))
    }
}
