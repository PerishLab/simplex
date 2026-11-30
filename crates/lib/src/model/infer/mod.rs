mod call;
mod kind;
mod list;
pub(crate) mod sam;

pub(crate) use self::kind::{compatible, forbidden, scalar};

use self::kind::{substitute, unify};
use super::check::{Scope, Type};
use crate::code::{Code, Finding};
use crate::tree::{Contract, Expression, Spec};
use std::collections::BTreeMap;

impl<'a> Scope<'a> {
    pub(crate) fn infer(&mut self, expr: &Expression) -> Result<Type, Finding> {
        match expr {
            Expression::Number(text) => Ok(if text.contains('.') {
                Type::Float
            } else {
                Type::Integer
            }),
            Expression::Text(_) => Ok(Type::Scalar("Text".into())),
            Expression::Byte(_) => Ok(Type::Scalar("u8".into())),
            Expression::Word { text, .. } => Ok(self.word(text)),
            Expression::Group(inner) => self.infer(inner),
            Expression::Try(inner) => {
                let kind = self.infer(inner)?;
                Ok(match kind {
                    Type::Nominal(_) => Type::Unknown,
                    other => other,
                })
            }
            Expression::List {
                items,
                line,
                column,
                ..
            } => self.listed(items, (*line, *column)),
            Expression::Unary { operand, .. } => self.infer(operand),
            Expression::Borrow {
                mutable,
                target,
                line,
                column,
            } => {
                if *mutable {
                    self.writable(target, false, (*line, *column))?;
                }
                Ok(Type::Borrow {
                    mutable: *mutable,
                    inner: Box::new(self.infer(target)?),
                })
            }
            Expression::Index {
                base, start, limit, ..
            } => self.indexed(base, start, limit.as_deref()),
            Expression::Binary { .. } => self.binary(expr),
            Expression::Member { .. } => self.member(expr),
            Expression::Call { .. } => self.call(expr),
            Expression::Meta(block) => self.block(block),
            Expression::Record {
                module,
                name,
                fields,
                ..
            } => {
                for field in fields {
                    self.infer(&field.value)?;
                }
                Ok(Type::Nominal(module.as_ref().map_or_else(
                    || self.table.resolve(name),
                    |p| format!("{p}.{name}"),
                )))
            }
            Expression::Switch(dispatch) => self.dispatch(dispatch),
            Expression::Bucket(partition) => self.partition(partition),
            Expression::Loop(kind) => self.repetition(kind),
            Expression::Function { .. } => self.validate(expr, (None, false), (1, 1)),
        }
    }

    fn listed(&mut self, items: &[Expression], pos: (usize, usize)) -> Result<Type, Finding> {
        let mut element = Type::Unknown;
        for item in items {
            let current = self.infer(item)?;
            if !compatible(&element, &current) {
                return Err(Finding {
                    code: Code::Coercion,
                    line: pos.0,
                    column: pos.1,
                });
            }
            element = unify(element, current);
        }
        Ok(Type::List(Box::new(element)))
    }

    fn indexed(
        &mut self,
        base: &Expression,
        start: &Expression,
        limit: Option<&Expression>,
    ) -> Result<Type, Finding> {
        let container = self.infer(base)?;
        self.infer(start)?;
        if let Some(end) = limit {
            self.infer(end)?;
        }
        let peeled = match container {
            Type::Borrow { inner, .. } => *inner,
            other => other,
        };
        match peeled {
            Type::Slice(elem) => Ok(if limit.is_some() {
                Type::Slice(elem)
            } else {
                *elem
            }),
            Type::List(elem) => Ok(if limit.is_some() {
                Type::List(elem)
            } else {
                *elem
            }),
            _ => Ok(Type::Unknown),
        }
    }

    fn word(&self, text: &str) -> Type {
        if matches!(text, "true" | "false") {
            return Type::Scalar("bool".into());
        }
        if self.table.assets.contains(text) {
            return Type::Borrow {
                mutable: false,
                inner: Box::new(Type::Slice(Box::new(Type::Scalar("u8".into())))),
            };
        }
        self.locals.get(text).cloned().unwrap_or(Type::Unknown)
    }

    fn binary(&mut self, expr: &Expression) -> Result<Type, Finding> {
        let Expression::Binary {
            left,
            operator,
            right,
            line,
            column,
            ..
        } = expr
        else {
            return Ok(Type::Unknown);
        };
        let lhs = self.infer(left)?;
        let rhs = self.infer(right)?;
        if !compatible(&lhs, &rhs) {
            return Err(Finding {
                code: Code::Coercion,
                line: *line,
                column: *column,
            });
        }
        if matches!(
            operator.as_str(),
            "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||"
        ) {
            return Ok(Type::Scalar("bool".into()));
        }
        Ok(unify(lhs, rhs))
    }

    fn member(&mut self, expr: &Expression) -> Result<Type, Finding> {
        let Expression::Member {
            base,
            field,
            generics,
            line,
            column,
            ..
        } = expr
        else {
            return Ok(Type::Unknown);
        };
        if let Expression::Word { text, .. } = base.as_ref()
            && text
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_uppercase())
        {
            return Ok(Type::Nominal(self.table.resolve(text)));
        }
        let owner = self.infer(base)?;
        if field == "await" {
            return Ok(match owner {
                Type::Fiber(inner) => *inner,
                _ => Type::Unknown,
            });
        }
        if matches!(field.as_str(), "all" | "race")
            && let Type::List(elem) = &owner
            && let Type::Fiber(inner) = elem.as_ref()
        {
            return Ok(if field == "all" {
                Type::Fiber(Box::new(Type::List(inner.clone())))
            } else {
                Type::Fiber(inner.clone())
            });
        }
        if matches!(field.as_str(), "into" | "as")
            && let [target] = generics.as_slice()
        {
            return Ok(self.from(target));
        }
        self.projected(owner, field, (*line, *column))
    }

    pub(super) fn instantiate(&self, spec: &Spec, map: &BTreeMap<&str, &Type>) -> Type {
        match spec {
            Spec::Named {
                module: None,
                name,
                arguments,
            } if arguments.is_empty() => map
                .get(name.as_str())
                .map_or_else(|| self.from(spec), |bound| (*bound).clone()),
            Spec::Named {
                module: None,
                name,
                arguments,
            } if name == "Fiber" && arguments.len() == 1 => {
                Type::Fiber(Box::new(self.instantiate(&arguments[0], map)))
            }
            Spec::Named {
                module: None,
                name,
                arguments,
            } if name == "List" && arguments.len() == 1 => {
                Type::List(Box::new(self.instantiate(&arguments[0], map)))
            }
            Spec::Borrow { mutable, target } => Type::Borrow {
                mutable: *mutable,
                inner: Box::new(self.instantiate(target, map)),
            },
            Spec::Slice(inner) => Type::Slice(Box::new(self.instantiate(inner, map))),
            _ => self.from(spec),
        }
    }

    pub(super) fn inputs(
        &self,
        base: &Expression,
        contract: &Contract,
        field: &str,
    ) -> Vec<Option<Spec>> {
        let Some(req) = contract.methods.iter().find(|m| m.name == field) else {
            return Vec::new();
        };
        let args = self.args(base);
        let map: BTreeMap<&str, &Spec> = contract
            .generics
            .iter()
            .map(|g| g.name.as_str())
            .zip(args)
            .collect();
        let skip = usize::from(req.inputs.first().is_some_and(|p| p.name == "self"));
        req.inputs
            .iter()
            .skip(skip)
            .map(|p| p.annotation.as_ref().map(|s| substitute(s, &map)))
            .collect()
    }

    fn args(&self, base: &Expression) -> &[Spec] {
        let Expression::Word { text, .. } = base else {
            return &[];
        };
        let Some(mut spec) = self.specs.get(text) else {
            return &[];
        };
        while let Spec::Borrow { target, .. } = spec {
            spec = target;
        }
        match spec {
            Spec::Named { arguments, .. } => arguments,
            _ => &[],
        }
    }
}
