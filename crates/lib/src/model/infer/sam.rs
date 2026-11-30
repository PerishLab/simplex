use super::kind::{compatible, substitute};
use crate::code::{Code, Finding};
use crate::model::Table;
use crate::model::check::{Scope, Type};
use crate::tree::{Body, Expression, Generic, Parameter, Spec, Statement};
use std::collections::BTreeMap;

pub(crate) struct Target {
    pub(crate) asynchronous: bool,
    pub(crate) inputs: Vec<Spec>,
    pub(crate) output: Option<Spec>,
}

pub(crate) fn resolve(
    table: &Table,
    spec: &Spec,
    pos: (usize, usize),
) -> Result<Option<Target>, Finding> {
    match spec {
        Spec::Callable {
            asynchronous,
            inputs,
            output,
        } => Ok(Some(Target {
            asynchronous: *asynchronous,
            inputs: inputs.clone(),
            output: output.as_deref().cloned(),
        })),
        Spec::Borrow { mutable, target } => borrowed(table, *mutable, target, pos),
        Spec::Named {
            module: None, name, ..
        } if table.interfaces.contains_key(&table.resolve(name)) => {
            Err(fault(Code::Conformance, pos))
        }
        _ => Err(fault(Code::Coercion, pos)),
    }
}

fn borrowed(
    table: &Table,
    mutable: bool,
    target: &Spec,
    pos: (usize, usize),
) -> Result<Option<Target>, Finding> {
    let Spec::Named {
        module,
        name,
        arguments,
    } = target
    else {
        return Err(fault(Code::Coercion, pos));
    };
    if let Some(prefix) = module {
        return if table.imports.contains(prefix) {
            Ok(None)
        } else {
            Err(fault(Code::Conformance, pos))
        };
    }
    let resolved = table.resolve(name);
    let Some(contract) = table.interfaces.get(&resolved) else {
        let code = if table.structs.contains_key(&resolved) || table.enums.contains_key(&resolved) {
            Code::Coercion
        } else {
            Code::Conformance
        };
        return Err(fault(code, pos));
    };
    if contract.methods.len() != 1 || arguments.len() != contract.generics.len() {
        return Err(fault(Code::Conformance, pos));
    }
    let req = &contract.methods[0];
    let receiver = req.inputs.first().is_some_and(|p| p.name == "self");
    if receiver
        && !mutable
        && matches!(
            req.inputs[0].annotation,
            Some(Spec::Borrow { mutable: true, .. })
        )
    {
        return Err(fault(Code::Mutable, pos));
    }
    let map: BTreeMap<&str, &Spec> = contract
        .generics
        .iter()
        .map(|g| g.name.as_str())
        .zip(arguments)
        .collect();
    let mut inputs = Vec::new();
    for param in &req.inputs[usize::from(receiver)..] {
        let Some(ann) = &param.annotation else {
            return Err(fault(Code::Conformance, pos));
        };
        inputs.push(substitute(ann, &map));
    }
    let output = req.output.as_ref().map(|spec| substitute(spec, &map));
    Ok(Some(Target {
        asynchronous: req.asynchronous,
        inputs,
        output,
    }))
}

impl<'a> Scope<'a> {
    pub(crate) fn expect(
        &mut self,
        expr: &Expression,
        expected: Option<&Spec>,
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        if let Expression::Borrow {
            mutable,
            target,
            line,
            column,
        } = expr
            && matches!(target.as_ref(), Expression::Function { .. })
        {
            return self.wrapped(target, expected, (*mutable, (*line, *column)));
        }
        if matches!(expr, Expression::Function { .. }) {
            return self.directed(expr, expected, pos);
        }
        self.infer(expr)
    }

    fn wrapped(
        &self,
        target: &Expression,
        expected: Option<&Spec>,
        origin: (bool, (usize, usize)),
    ) -> Result<Type, Finding> {
        let (mutable, pos) = origin;
        let Some(spec) = expected else {
            self.validate(target, (None, false), pos)?;
            return Ok(Type::Borrow {
                mutable,
                inner: Box::new(Type::Unknown),
            });
        };
        let Spec::Borrow { mutable: want, .. } = spec else {
            return Err(fault(Code::Coercion, pos));
        };
        if *want && !mutable {
            return Err(fault(Code::Mutable, pos));
        }
        let resolved = resolve(self.table, spec, pos)?;
        self.validate(target, (resolved.as_ref(), true), pos)?;
        Ok(self.from(spec))
    }

    fn directed(
        &self,
        expr: &Expression,
        expected: Option<&Spec>,
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        let Some(spec) = expected else {
            return self.validate(expr, (None, false), pos);
        };
        let resolved = resolve(self.table, spec, pos)?;
        self.validate(expr, (resolved.as_ref(), true), pos)?;
        Ok(self.from(spec))
    }

    pub(super) fn validate(
        &self,
        expr: &Expression,
        context: (Option<&Target>, bool),
        pos: (usize, usize),
    ) -> Result<Type, Finding> {
        let Expression::Function {
            asynchronous,
            generics,
            inputs,
            output,
            body,
        } = expr
        else {
            return Ok(Type::Unknown);
        };
        if let Some(want) = context.0 {
            if *asynchronous != want.asynchronous {
                return Err(fault(Code::Mismatch, pos));
            }
            if inputs.len() != want.inputs.len() {
                return Err(fault(Code::Conformance, pos));
            }
        }
        let mut inner = self.child();
        bind(&mut inner, generics, inputs, context)?;
        let ret = context.0.and_then(|t| t.output.as_ref());
        if context.0.is_some() && ret.is_none() && output.is_some() {
            return Err(fault(Code::Conformance, pos));
        }
        let actual = inner.returned(body, output.as_ref().or(ret))?;
        finish(&inner, output.as_ref(), ret, (&actual, pos))?;
        Ok(Type::Unknown)
    }

    fn returned(&mut self, body: &Body, expected: Option<&Spec>) -> Result<Type, Finding> {
        if let Some(spec) = expected
            && let Body::Block(block) = body
            && let Some((last, prefix)) = block.items.split_last()
            && let Statement::Evaluate(expr) = &last.statement
        {
            self.items(prefix)?;
            return self.expect(expr, Some(spec), (last.line, last.column));
        }
        self.body(body)
    }
}

fn bind(
    inner: &mut Scope<'_>,
    generics: &[Generic],
    inputs: &[Parameter],
    context: (Option<&Target>, bool),
) -> Result<(), Finding> {
    for item in generics {
        inner
            .generics
            .insert(item.name.clone(), item.bounds.clone());
    }
    for (index, param) in inputs.iter().enumerate() {
        let kind = typed(inner, param, index, context)?;
        if let Some(spec) = param
            .annotation
            .as_ref()
            .or_else(|| context.0.and_then(|want| want.inputs.get(index)))
        {
            inner.specs.insert(param.name.clone(), spec.clone());
        }
        inner.fixed.remove(&param.name);
        inner.locals.insert(param.name.clone(), kind);
    }
    Ok(())
}

fn typed(
    inner: &Scope<'_>,
    param: &Parameter,
    index: usize,
    context: (Option<&Target>, bool),
) -> Result<Type, Finding> {
    match (&param.annotation, context.0) {
        (Some(ann), Some(want)) => {
            let declared = inner.from(ann);
            let expected = inner.from(&want.inputs[index]);
            if !compatible(&expected, &declared) {
                return Err(fault(Code::Coercion, (param.line, param.column)));
            }
            Ok(declared)
        }
        (Some(ann), None) => Ok(inner.from(ann)),
        (None, Some(want)) => Ok(inner.from(&want.inputs[index])),
        (None, None) if context.1 => Ok(Type::Unknown),
        (None, None) => Err(fault(Code::Signature, (param.line, param.column))),
    }
}

fn finish(
    inner: &Scope<'_>,
    output: Option<&Spec>,
    expected: Option<&Spec>,
    result: (&Type, (usize, usize)),
) -> Result<(), Finding> {
    if let Some(spec) = output {
        let declared = inner.from(spec);
        let ok = compatible(&declared, result.0)
            && expected.is_none_or(|want| compatible(&inner.from(want), &declared));
        return if ok {
            Ok(())
        } else {
            Err(fault(Code::Coercion, result.1))
        };
    }
    if expected.is_some_and(|want| !compatible(&inner.from(want), result.0)) {
        return Err(fault(Code::Coercion, result.1));
    }
    Ok(())
}

fn fault(code: Code, pos: (usize, usize)) -> Finding {
    Finding {
        code,
        line: pos.0,
        column: pos.1,
    }
}
