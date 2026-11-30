use super::Table;
use super::infer::{compatible, forbidden, scalar};
use crate::code::{Code, Finding};
use crate::tree::{
    Binding, Block, Body, Branch, Dispatch, Expression, Item, Loop, Outcome, Partition, Program,
    Spec, Statement,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    Integer,
    Float,
    Scalar(String),
    Nominal(String),
    Applied(String, Vec<Type>),
    Generic(String),
    Borrow { mutable: bool, inner: Box<Type> },
    Slice(Box<Type>),
    List(Box<Type>),
    Fiber(Box<Type>),
    Unknown,
}

pub(crate) fn verify(table: &Table, program: &Program) -> Result<(), Finding> {
    let mut scope = Scope {
        table,
        locals: BTreeMap::new(),
        fixed: program
            .items
            .iter()
            .filter_map(|item| match &item.statement {
                Statement::Bind(b) if !b.mutable => Some(b.name.clone()),
                _ => None,
            })
            .collect(),
        specs: BTreeMap::new(),
        generics: BTreeMap::new(),
    };
    scope.items(&program.items)?;
    Ok(())
}

pub(crate) struct Scope<'a> {
    pub(crate) table: &'a Table,
    pub(crate) locals: BTreeMap<String, Type>,
    pub(crate) fixed: BTreeSet<String>,
    pub(crate) specs: BTreeMap<String, Spec>,
    pub(crate) generics: BTreeMap<String, Vec<String>>,
}

impl<'a> Scope<'a> {
    pub(crate) fn child(&self) -> Self {
        Self {
            table: self.table,
            locals: self.locals.clone(),
            fixed: self.fixed.clone(),
            specs: self.specs.clone(),
            generics: self.generics.clone(),
        }
    }

    pub(crate) fn from(&self, spec: &Spec) -> Type {
        match spec {
            Spec::Named {
                module,
                name,
                arguments,
            } => {
                if let Some(prefix) = module {
                    return Type::Nominal(format!("{prefix}.{name}"));
                }
                if name == "Fiber"
                    && let [arg] = arguments.as_slice()
                {
                    return Type::Fiber(Box::new(self.from(arg)));
                }
                if name == "List"
                    && let [arg] = arguments.as_slice()
                {
                    return Type::List(Box::new(self.from(arg)));
                }
                if self.generics.contains_key(name) {
                    return Type::Generic(name.clone());
                }
                if scalar(name) {
                    return Type::Scalar(name.clone());
                }
                let resolved = self.table.resolve(name);
                if arguments.is_empty() {
                    Type::Nominal(resolved)
                } else {
                    Type::Applied(resolved, arguments.iter().map(|a| self.from(a)).collect())
                }
            }
            Spec::Borrow { mutable, target } => Type::Borrow {
                mutable: *mutable,
                inner: Box::new(self.from(target)),
            },
            Spec::Slice(inner) => Type::Slice(Box::new(self.from(inner))),
            Spec::Callable { .. } => Type::Unknown,
        }
    }

    pub(crate) fn items(&mut self, list: &[Item]) -> Result<Type, Finding> {
        let mut last = Type::Unknown;
        for item in list {
            last = self.statement(item)?;
        }
        Ok(last)
    }

    fn statement(&mut self, item: &Item) -> Result<Type, Finding> {
        match &item.statement {
            Statement::Bind(binding) => self.bind(binding, (item.line, item.column)),
            Statement::Conform(conf) => {
                for entry in &conf.methods {
                    self.infer(&entry.value)?;
                }
                Ok(Type::Unknown)
            }
            Statement::Assign { target, value, .. } => {
                self.writable(target, true, (item.line, item.column))?;
                let lhs = self.infer(target)?;
                let expected = self.target(target);
                let rhs = self.expect(value, expected.as_ref(), (item.line, item.column))?;
                if !compatible(&lhs, &rhs) {
                    return Err(Finding {
                        code: Code::Coercion,
                        line: item.line,
                        column: item.column,
                    });
                }
                Ok(Type::Unknown)
            }
            Statement::For {
                item: name,
                source,
                body,
                ..
            } => {
                let kind = self.infer(source)?;
                let mut inner = self.child();
                let elem = if matches!(kind, Type::Integer) {
                    Type::Integer
                } else {
                    Type::Unknown
                };
                inner.fixed.remove(name);
                inner.locals.insert(name.clone(), elem);
                inner.block(body)?;
                Ok(Type::Unknown)
            }
            Statement::Loop(kind) => self.repetition(kind),
            Statement::Evaluate(expr) => self.infer(expr),
            _ => Ok(Type::Unknown),
        }
    }

    fn bind(&mut self, binding: &Binding, pos: (usize, usize)) -> Result<Type, Finding> {
        let actual = self.expect(&binding.value, binding.annotation.as_ref(), pos)?;
        let chosen = if let Some(spec) = &binding.annotation {
            let expected = self.from(spec);
            if !compatible(&expected, &actual) {
                return Err(Finding {
                    code: Code::Coercion,
                    line: pos.0,
                    column: pos.1,
                });
            }
            self.specs.insert(binding.name.clone(), spec.clone());
            expected
        } else {
            if let Some(spec) = self.target(&binding.value) {
                self.specs.insert(binding.name.clone(), spec);
            }
            actual
        };
        if binding.mutable {
            self.fixed.remove(&binding.name);
        } else {
            self.fixed.insert(binding.name.clone());
        }
        self.locals.insert(binding.name.clone(), chosen);
        Ok(Type::Unknown)
    }

    fn target(&self, expr: &Expression) -> Option<Spec> {
        if let Expression::Word { text, .. } = expr {
            return self.specs.get(text).cloned();
        }
        None
    }

    pub(crate) fn block(&mut self, block: &Block) -> Result<Type, Finding> {
        self.child().items(&block.items)
    }

    pub(crate) fn repetition(&mut self, kind: &Loop) -> Result<Type, Finding> {
        match kind {
            Loop::Block(block) => self.block(block),
            Loop::Switch(dispatch) => self.dispatch(dispatch),
            Loop::Bucket(partition) => self.partition(partition),
        }
    }

    pub(crate) fn dispatch(&mut self, dispatch: &Dispatch) -> Result<Type, Finding> {
        let subject = self.infer(&dispatch.subject)?;
        if let Type::Nominal(name) | Type::Applied(name, _) = &subject
            && self.table.structs.contains_key(name)
        {
            return Err(Finding {
                code: Code::Scrutinee,
                line: dispatch.line,
                column: dispatch.column,
            });
        }
        let mut out = Type::Unknown;
        for arm in &dispatch.arms {
            out = self.branch(arm)?;
        }
        Ok(out)
    }

    pub(crate) fn partition(&mut self, partition: &Partition) -> Result<Type, Finding> {
        if let Some(subject) = &partition.subject {
            self.infer(subject)?;
        }
        let mut out = Type::Unknown;
        for arm in &partition.arms {
            let current = self.branch(arm)?;
            if forbidden(&current, self.table) {
                return Err(Finding {
                    code: Code::Outcome,
                    line: arm.line,
                    column: arm.column,
                });
            }
            out = current;
        }
        Ok(out)
    }

    fn branch(&mut self, arm: &Branch) -> Result<Type, Finding> {
        let mut inner = self.child();
        match &arm.outcome {
            Outcome::Value(expr) | Outcome::Break(Some(expr)) => inner.infer(expr),
            Outcome::Break(None) | Outcome::Continue => Ok(Type::Unknown),
            Outcome::Block(block) => inner.block(block),
        }
    }

    pub(crate) fn body(&mut self, body: &Body) -> Result<Type, Finding> {
        match body {
            Body::Block(block) => self.items(&block.items),
            Body::Switch(dispatch) => self.dispatch(dispatch),
            Body::Bucket(partition) => self.partition(partition),
            Body::Loop(kind) => self.repetition(kind),
        }
    }
}
