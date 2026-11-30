use crate::code::{Code, Finding};
use crate::model::Table;
use crate::model::check::{Scope, Type};
use crate::tree::{Expression, Spec};
use std::collections::BTreeMap;

pub(crate) fn scalar(name: &str) -> bool {
    matches!(
        name,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "isize"
            | "f32"
            | "f64"
            | "bool"
            | "Text"
            | "Bytes"
    )
}

pub(crate) fn integer(name: &str) -> bool {
    matches!(
        name,
        "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
    )
}

pub(crate) fn compatible(expected: &Type, actual: &Type) -> bool {
    match (expected, actual) {
        (Type::Unknown, _) | (_, Type::Unknown) => true,
        (a, b) if a == b => true,
        (
            Type::Borrow {
                mutable: em,
                inner: ei,
            },
            Type::Borrow {
                mutable: am,
                inner: ai,
            },
        ) => (!*em || *am) && compatible(ei, ai),
        (Type::Applied(en, ea), Type::Applied(an, aa)) => {
            en == an && ea.len() == aa.len() && ea.iter().zip(aa).all(|(x, y)| compatible(x, y))
        }
        (Type::Applied(name, _), Type::Nominal(other))
        | (Type::Nominal(other), Type::Applied(name, _)) => name == other,
        (Type::Slice(ei), Type::Slice(ai))
        | (Type::List(ei), Type::List(ai))
        | (Type::Fiber(ei), Type::Fiber(ai)) => compatible(ei, ai),
        (Type::Scalar(name), Type::Integer) | (Type::Integer, Type::Scalar(name)) => integer(name),
        (Type::Scalar(name), Type::Float) | (Type::Float, Type::Scalar(name)) => {
            matches!(name.as_str(), "f32" | "f64")
        }
        _ => false,
    }
}

pub(crate) fn unify(left: Type, right: Type) -> Type {
    match (left, right) {
        (Type::Scalar(name), _) | (_, Type::Scalar(name)) => Type::Scalar(name),
        (Type::Nominal(name), _) | (_, Type::Nominal(name)) => Type::Nominal(name),
        (a, _) => a,
    }
}

pub(crate) fn forbidden(kind: &Type, table: &Table) -> bool {
    match kind {
        Type::Integer
        | Type::Float
        | Type::Scalar(_)
        | Type::Borrow { .. }
        | Type::Slice(_)
        | Type::List(_)
        | Type::Fiber(_) => true,
        Type::Nominal(name) | Type::Applied(name, _) => table.structs.contains_key(name),
        _ => false,
    }
}

pub(crate) fn element(container: Type) -> Option<Type> {
    match container {
        Type::Borrow { inner, .. } => match *inner {
            Type::Slice(elem) => Some(Type::Borrow {
                mutable: false,
                inner: elem,
            }),
            _ => None,
        },
        Type::Slice(elem) | Type::List(elem) => Some(*elem),
        _ => None,
    }
}

pub(crate) fn nominal(actual: &Type) -> Option<&str> {
    match actual {
        Type::Nominal(name) | Type::Applied(name, _) => Some(name),
        Type::Borrow { inner, .. } => nominal(inner),
        _ => None,
    }
}

pub(crate) fn wrap(asynchronous: bool, kind: Type) -> Type {
    if asynchronous {
        Type::Fiber(Box::new(kind))
    } else {
        kind
    }
}

pub(crate) fn substitute(spec: &Spec, map: &BTreeMap<&str, &Spec>) -> Spec {
    match spec {
        Spec::Named {
            module: None,
            name,
            arguments,
        } if arguments.is_empty() => map
            .get(name.as_str())
            .map_or_else(|| spec.clone(), |bound| (*bound).clone()),
        Spec::Named {
            module,
            name,
            arguments,
        } => Spec::Named {
            module: module.clone(),
            name: name.clone(),
            arguments: arguments.iter().map(|a| substitute(a, map)).collect(),
        },
        Spec::Borrow { mutable, target } => Spec::Borrow {
            mutable: *mutable,
            target: Box::new(substitute(target, map)),
        },
        Spec::Slice(inner) => Spec::Slice(Box::new(substitute(inner, map))),
        Spec::Callable {
            asynchronous,
            inputs,
            output,
        } => Spec::Callable {
            asynchronous: *asynchronous,
            inputs: inputs.iter().map(|i| substitute(i, map)).collect(),
            output: output.as_deref().map(|o| Box::new(substitute(o, map))),
        },
    }
}

impl Scope<'_> {
    pub(crate) fn writable(
        &self,
        target: &Expression,
        rebind: bool,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        let mut place = target;
        let mut direct = rebind;
        let name = loop {
            match place {
                Expression::Word { text, .. } => break text,
                Expression::Group(inner) => place = inner,
                Expression::Member { base, .. } | Expression::Index { base, .. } => {
                    place = base;
                    direct = false;
                }
                _ => return Ok(()),
            }
        };
        if self.table.imports.contains(name) && !self.locals.contains_key(name) {
            return Err(Finding {
                code: Code::Global,
                line: pos.0,
                column: pos.1,
            });
        }
        let borrowed = matches!(
            self.locals.get(name),
            Some(Type::Borrow { mutable: true, .. })
        );
        if self.fixed.contains(name) && (direct || !borrowed) {
            return Err(Finding {
                code: Code::Mutable,
                line: pos.0,
                column: pos.1,
            });
        }
        Ok(())
    }
}
