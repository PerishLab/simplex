use crate::front::types::{Facet, Map};
use crate::front::world::{Shape, Shapes};
use crate::layout::Type;
use crate::lower::frame::Frame;
use crate::tree::{Expression, Statement};
use simplex::Code;
use simplex::tree as syntax;

type Expected<'a> = (&'a str, Option<&'a syntax::Spec>, &'a Type);

impl<'b, 'a> Frame<'b, 'a> {
    pub(super) fn signature(
        &mut self,
        facet: &Facet,
        contract: &syntax::Contract,
        func: (&[syntax::Parameter], Option<&syntax::Spec>, (usize, usize)),
        cname: &str,
    ) -> (Vec<(String, Type)>, Type) {
        let (inputs, output, pos) = func;
        let req = &contract.methods[0];
        let recv = req.inputs.first().is_some_and(|p| p.name == "self");
        let mparams = &req.inputs[usize::from(recv)..];
        let (mut isubst, mut ssubst) = (Map::new(), Shapes::new());
        isubst.insert(String::from("Self"), Type::Trait(cname.to_owned()));
        ssubst.insert(String::from("Self"), Shape::Unknown);
        for (g, arg) in contract.generics.iter().zip(&facet.arguments) {
            isubst.insert(g.name.clone(), arg.clone());
        }
        for (g, shape) in contract.generics.iter().zip(&facet.shapes) {
            ssubst.insert(g.name.clone(), shape.clone());
        }
        let mut cparams = Vec::with_capacity(inputs.len());
        for (idx, param) in inputs.iter().enumerate() {
            let rspec = mparams.get(idx).and_then(|p| p.annotation.as_ref());
            let actual = self.parameter((&facet.owner, rspec), param, (&isubst, &ssubst));
            cparams.push((param.name.clone(), actual));
        }
        let wout = self
            .engine
            .typing
            .optional(&facet.owner, req.output.as_ref(), &isubst);
        let ret = match output {
            Some(ann) => {
                let declared = self.engine.typing.resolve(&self.stem, ann, &self.subst);
                if req.output.is_none() {
                    self.engine.record(Code::Conformance, pos);
                } else if !self.aligned(
                    (&facet.owner, req.output.as_ref(), &wout),
                    (ann, &declared),
                    &ssubst,
                ) {
                    self.engine.record(Code::Coercion, pos);
                }
                declared
            }
            None => wout,
        };
        (cparams, ret)
    }

    fn parameter(
        &mut self,
        slot: (&str, Option<&syntax::Spec>),
        param: &syntax::Parameter,
        substs: (&Map, &Shapes),
    ) -> Type {
        let want = self.engine.typing.optional(slot.0, slot.1, substs.0);
        let Some(ann) = &param.annotation else {
            return want;
        };
        let declared = self.engine.typing.resolve(&self.stem, ann, &self.subst);
        if !self.aligned((slot.0, slot.1, &want), (ann, &declared), substs.1) {
            self.engine
                .record(Code::Coercion, (param.line, param.column));
        }
        declared
    }

    fn aligned(
        &self,
        expected: Expected<'_>,
        actual: (&syntax::Spec, &Type),
        ssubst: &Shapes,
    ) -> bool {
        let (owner, rspec, want) = expected;
        let (ann, declared) = actual;
        if !compatible(want, declared) {
            return false;
        }
        let Some(req) = rspec else {
            return true;
        };
        let world = self.engine.world;
        let left = world.shape(owner, req, ssubst);
        let right = world.shape(&self.stem, ann, &Shapes::new());
        left.matches(&right)
    }
}

pub(super) fn verifybody(stmts: &[Statement], inferred: &Type, expected: &Type) -> bool {
    if matches!(expected, Type::Void) {
        return true;
    }
    if !compatible(expected, inferred) {
        return false;
    }
    for stmt in stmts.iter().rev() {
        if let Statement::Bind { name, value, .. } = stmt
            && name.starts_with("$ret")
        {
            return checkexpr(value, expected);
        }
    }
    true
}

fn checkexpr(expr: &Expression, expected: &Type) -> bool {
    match expr {
        Expression::Branch {
            then, otherwise, ..
        } => checkexpr(then, expected) && checkexpr(otherwise, expected),
        Expression::Switch { cases, .. } => cases.iter().all(|c| checkexpr(&c.body, expected)),
        Expression::Block {
            tail: Some(tail), ..
        } => checkexpr(tail, expected),
        Expression::Block {
            tail: None,
            kind: Type::Void,
            ..
        } => true,
        other => kindof(other).is_none_or(|actual| compatible(expected, &actual)),
    }
}

fn kindof(expr: &Expression) -> Option<Type> {
    match expr {
        Expression::Void => Some(Type::Void),
        Expression::Bool(_) => Some(Type::Bool),
        Expression::Bytes(_) => Some(Type::Slice(Box::new(Type::Unsigned(1)))),
        Expression::Length(_) => Some(Type::Unsigned(8)),
        Expression::Int(_, k)
        | Expression::Float(_, k)
        | Expression::Local(_, k)
        | Expression::Symbol(_, k)
        | Expression::Unary { kind: k, .. }
        | Expression::Binary { kind: k, .. }
        | Expression::Cast { kind: k, .. }
        | Expression::Borrow { kind: k, .. }
        | Expression::Load { kind: k, .. }
        | Expression::Coerce { kind: k, .. }
        | Expression::Call { kind: k, .. }
        | Expression::Indirect { kind: k, .. }
        | Expression::Virtual { kind: k, .. }
        | Expression::Record { kind: k, .. }
        | Expression::Variant { kind: k, .. }
        | Expression::Window { kind: k, .. }
        | Expression::Index { kind: k, .. }
        | Expression::Loop { kind: k, .. } => Some(k.clone()),
        _ => None,
    }
}

pub(super) fn compatible(expected: &Type, actual: &Type) -> bool {
    if expected == actual {
        return true;
    }
    if let (Type::Trait(to), Type::Trait(from)) = (expected, actual) {
        return from.strip_prefix("var$") == Some(to.as_str());
    }
    false
}
