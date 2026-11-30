use super::kind::{element, nominal, wrap};
use crate::code::{Code, Finding};
use crate::model::Signature;
use crate::model::check::{Scope, Type};
use crate::tree::{Expression, Generic, Spec};
use std::collections::BTreeMap;

impl<'a> Scope<'a> {
    pub(super) fn projected(
        &self,
        owner: Type,
        field: &str,
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        let peeled = match owner {
            Type::Borrow { inner, .. } => *inner,
            other => other,
        };
        if let Type::Nominal(name) = &peeled {
            return self.named((name, &[]), field, pos);
        }
        if let Type::Applied(name, args) = &peeled {
            return self.named((name, args), field, pos);
        }
        if let Type::Generic(param) = &peeled
            && let Some(bounds) = self.generics.get(param)
        {
            return self.bounded(bounds, field, pos);
        }
        Ok(Type::Unknown)
    }

    fn named(
        &self,
        owner: (&str, &[Type]),
        field: &str,
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        let (name, args) = owner;
        if name == "Origin" {
            return Ok(match field {
                "line" | "column" => Type::Scalar("u64".into()),
                "package" | "module" | "file" => Type::Scalar("str".into()),
                _ => Type::Unknown,
            });
        }
        if let Some(spec) = self.table.field(name, field) {
            return Ok(self.from(&spec));
        }
        if self.table.ambiguous(name, field) {
            return Err(Finding {
                code: Code::Conformance,
                line: pos.0,
                column: pos.1,
            });
        }
        if let Some(sig) = self.table.method(name, field) {
            let out = sig.output.as_ref().map_or(Type::Unknown, |s| self.from(s));
            return Ok(wrap(sig.asynchronous, out));
        }
        if let Some(contract) = self.table.interfaces.get(name)
            && let Some(req) = contract.methods.iter().find(|m| m.name == field)
        {
            let map: BTreeMap<&str, &Type> = contract
                .generics
                .iter()
                .map(|g| g.name.as_str())
                .zip(args)
                .collect();
            let out = req
                .output
                .as_ref()
                .map_or(Type::Unknown, |s| self.instantiate(s, &map));
            return Ok(wrap(req.asynchronous, out));
        }
        Ok(Type::Unknown)
    }

    fn bounded(
        &self,
        bounds: &[String],
        field: &str,
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        let mut found = None;
        let mut count = 0usize;
        for bound in bounds {
            let Some(contract) = self.table.interfaces.get(&self.table.resolve(bound)) else {
                continue;
            };
            let Some(req) = contract.methods.iter().find(|m| m.name == field) else {
                continue;
            };
            count += 1;
            let out = req.output.as_ref().map_or(Type::Unknown, |s| self.from(s));
            found = Some(wrap(req.asynchronous, out));
        }
        if count >= 2 {
            return Err(Finding {
                code: Code::Conformance,
                line: pos.0,
                column: pos.1,
            });
        }
        Ok(found.unwrap_or(Type::Unknown))
    }

    pub(super) fn call(&mut self, expr: &Expression) -> Result<Type, Finding> {
        let Expression::Call {
            callee,
            arguments,
            line,
            column,
            ..
        } = expr
        else {
            return Ok(Type::Unknown);
        };
        let pos = (*line, *column);
        if let Some(list) = self.filled(callee, arguments, pos)? {
            return Ok(list);
        }
        if let Some(mapped) = self.mapped(callee, arguments)? {
            return Ok(mapped);
        }
        if let Expression::Word { text, .. } = callee.as_ref()
            && let Some(kind) = self.intrinsic(text, arguments)?
        {
            return Ok(kind);
        }
        if matches!(callee.as_ref(), Expression::Member { field, .. } if field == "len") {
            self.infer(callee)?;
            return Ok(Type::Scalar("usize".into()));
        }
        let specs = self.expected(callee, pos)?;
        let mut actuals = Vec::new();
        for (index, arg) in arguments.iter().enumerate() {
            let want = specs.get(index).and_then(Option::as_ref);
            actuals.push(self.expect(arg, want, pos)?);
        }
        let mut target = callee.as_ref();
        while let Expression::Group(inner) = target {
            target = inner;
        }
        if let Expression::Word { text, .. } = target {
            if let Some(Spec::Callable {
                asynchronous,
                output,
                ..
            }) = self.specs.get(text)
            {
                let out = output.as_deref().map_or(Type::Unknown, |s| self.from(s));
                return Ok(wrap(*asynchronous, out));
            }
            if let Some(sig) = self.table.functions.get(text) {
                self.bounds(sig, &actuals, pos)?;
                let out = sig.output.as_ref().map_or(Type::Unknown, |s| self.from(s));
                return Ok(wrap(sig.asynchronous, out));
            }
        }
        self.infer(callee)
    }

    fn expected(
        &mut self,
        mut callee: &Expression,
        pos: (usize, usize),
    ) -> Result<Vec<Option<Spec>>, Finding> {
        while let Expression::Group(inner) = callee {
            callee = inner;
        }
        if let Expression::Word { text, .. } = callee {
            if let Some(Spec::Callable { inputs, .. }) = self.specs.get(text) {
                return Ok(inputs.iter().cloned().map(Some).collect());
            }
            return Ok(self
                .table
                .functions
                .get(text)
                .map_or_else(Vec::new, |sig| sig.inputs.clone()));
        }
        let Expression::Member { base, field, .. } = callee else {
            return Ok(Vec::new());
        };
        let owner = self.infer(base)?;
        let peeled = match owner {
            Type::Borrow { inner, .. } => *inner,
            other => other,
        };
        let (Type::Nominal(name) | Type::Applied(name, _)) = peeled else {
            return Ok(Vec::new());
        };
        if self.table.ambiguous(&name, field) {
            return Err(Finding {
                code: Code::Conformance,
                line: pos.0,
                column: pos.1,
            });
        }
        if let Some(sig) = self.table.method(&name, field) {
            return Ok(sig.inputs.iter().skip(1).cloned().collect());
        }
        if let Some(contract) = self.table.interfaces.get(&name) {
            return Ok(self.inputs(base, contract, field));
        }
        Ok(Vec::new())
    }

    fn intrinsic(&mut self, name: &str, arguments: &[Expression]) -> Result<Option<Type>, Finding> {
        match name {
            "size" => Ok(Some(Type::Scalar("usize".into()))),
            "has" => Ok(Some(Type::Scalar("bool".into()))),
            "caller" => Ok(Some(Type::Nominal("Origin".into()))),
            "embed" => {
                for arg in arguments {
                    self.infer(arg)?;
                }
                let bytes = Type::Slice(Box::new(Type::Scalar("u8".into())));
                Ok(Some(Type::Borrow {
                    mutable: false,
                    inner: Box::new(bytes),
                }))
            }
            _ => Ok(None),
        }
    }

    fn mapped(
        &mut self,
        callee: &Expression,
        args: &[Expression],
    ) -> Result<Option<Type>, Finding> {
        let Expression::Member { base, field, .. } = callee else {
            return Ok(None);
        };
        if field != "map" {
            return Ok(None);
        }
        let [Expression::Function { inputs, body, .. }] = args else {
            return Ok(None);
        };
        let container = self.infer(base)?;
        let Some(item) = element(container) else {
            return Ok(None);
        };
        let mut inner = self.child();
        if let Some(first) = inputs.first() {
            inner.fixed.remove(&first.name);
            inner.locals.insert(first.name.clone(), item);
        }
        Ok(Some(Type::List(Box::new(inner.body(body)?))))
    }

    fn bounds(
        &self,
        sig: &Signature,
        actuals: &[Type],
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        for (spec, actual) in sig.inputs.iter().zip(actuals) {
            let Some(Spec::Named { name: param, .. }) = spec else {
                continue;
            };
            if let Some(clause) = sig.generics.iter().find(|item| item.name == *param) {
                self.satisfies(clause, actual, pos)?;
            }
        }
        Ok(())
    }

    fn satisfies(
        &self,
        clause: &Generic,
        actual: &Type,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        let Some(concrete) = nominal(actual) else {
            return Ok(());
        };
        if !self.table.structs.contains_key(concrete) && !self.table.enums.contains_key(concrete) {
            return Ok(());
        }
        for bound in &clause.bounds {
            if !self
                .table
                .satisfied
                .contains(&(concrete.to_owned(), self.table.resolve(bound)))
            {
                return Err(Finding {
                    code: Code::Conformance,
                    line: pos.0,
                    column: pos.1,
                });
            }
        }
        Ok(())
    }
}
