use super::Table;
use super::borrow::root;
use super::call::unwrap;
use super::count::Counter;
use super::fiber::mentions;
use crate::code::{Code, Finding};
use crate::tree::{Binding, Block, Body, Expression, Item, Parameter, Spec, Statement};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub(crate) struct Entry {
    pub(crate) mutable: bool,
    pub(crate) writable: bool,
    pub(crate) copyable: bool,
    pub(crate) lent: bool,
    pub(crate) nominal: Option<String>,
    pub(crate) moved: bool,
    pub(crate) depth: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Loan {
    pub(crate) holder: String,
    pub(crate) target: String,
    pub(crate) mutable: bool,
}

#[derive(Clone)]
pub(crate) struct Flow<'a> {
    pub(crate) table: &'a Table,
    pub(crate) asynchronous: bool,
    pub(crate) vars: BTreeMap<String, Entry>,
    pub(crate) loans: Vec<Loan>,
    pub(crate) depth: usize,
}

pub(crate) fn verify(
    table: &Table,
    asynchronous: bool,
    inputs: &[Parameter],
    body: &Body,
) -> Result<(), Finding> {
    let vars = inputs
        .iter()
        .map(|p| (p.name.clone(), parameter(table, p)))
        .collect();
    let mut state = Flow {
        table,
        asynchronous,
        vars,
        loans: Vec::new(),
        depth: 0,
    };
    state.body(body)
}

fn parameter(table: &Table, param: &Parameter) -> Entry {
    let Some(spec) = &param.annotation else {
        return Entry {
            copyable: true,
            ..Entry::default()
        };
    };
    let writable = matches!(spec, Spec::Borrow { mutable: true, .. });
    Entry {
        writable,
        copyable: !mentions(spec) && table.copyable(spec),
        lent: writable,
        nominal: table.nominal(spec),
        ..Entry::default()
    }
}

impl<'a> Flow<'a> {
    pub(crate) fn code(&self) -> Code {
        if self.asynchronous {
            Code::Concurrent
        } else {
            Code::Conflict
        }
    }

    pub(crate) fn body(&mut self, body: &Body) -> Result<(), Finding> {
        match body {
            Body::Block(block) => self.items(&block.items, self.loans.len()),
            Body::Switch(dispatch) => self.dispatch(dispatch),
            Body::Bucket(partition) => self.partition(partition),
            Body::Loop(kind) => self.repetition(kind),
        }
    }

    pub(crate) fn block(&mut self, block: &Block) -> Result<(), Finding> {
        let mut inner = self.clone();
        inner.depth = self.depth + 1;
        let pinned = inner.loans.len();
        inner.items(&block.items, pinned)?;
        for (name, entry) in &mut self.vars {
            if let Some(updated) = inner.vars.get(name) {
                entry.moved = updated.moved;
            }
        }
        for loan in inner.loans.into_iter().skip(pinned) {
            if self.vars.contains_key(&loan.holder) && !self.loans.contains(&loan) {
                self.loans.push(loan);
            }
        }
        Ok(())
    }

    pub(crate) fn items(&mut self, list: &[Item], pinned: usize) -> Result<(), Finding> {
        for (index, item) in list.iter().enumerate() {
            self.prune(&list[index..], pinned);
            self.statement(item)?;
        }
        Ok(())
    }

    pub(crate) fn prune(&mut self, tail: &[Item], pinned: usize) {
        let mut slot = 0usize;
        self.loans.retain(|loan| {
            let keep = slot < pinned || Counter::new(&loan.holder).items(tail) > 0;
            slot += 1;
            keep
        });
    }

    pub(crate) fn statement(&mut self, item: &Item) -> Result<(), Finding> {
        let pos = (item.line, item.column);
        match &item.statement {
            Statement::Bind(binding) => self.bind(binding, pos),
            Statement::Assign { target, value, .. } => self.assign(target, value, pos),
            Statement::For {
                item: name,
                source,
                body,
                ..
            } => self.iterate(name, source, body),
            Statement::Loop(kind) => self.repetition(kind),
            Statement::Evaluate(expr) => self.consume(expr),
            _ => Ok(()),
        }
    }

    fn iterate(&mut self, name: &str, source: &Expression, body: &Block) -> Result<(), Finding> {
        self.read(source)?;
        let mut inner = self.clone();
        inner.depth = self.depth + 1;
        let pinned = inner.loans.len();
        let slot = Entry {
            copyable: true,
            depth: inner.depth,
            ..Entry::default()
        };
        inner.vars.insert(name.to_owned(), slot);
        inner.block(body)?;
        for loan in inner.loans.into_iter().skip(pinned) {
            if self.vars.contains_key(&loan.holder) && !self.loans.contains(&loan) {
                self.loans.push(loan);
            }
        }
        Ok(())
    }

    fn bind(&mut self, binding: &Binding, pos: (usize, usize)) -> Result<(), Finding> {
        let inherited = self.inherited(&binding.value);
        let lent = matches!(binding.annotation, Some(Spec::Borrow { mutable: true, .. }))
            || matches!(binding.value, Expression::Borrow { mutable: true, .. })
            || inherited;
        let (copyable, nominal) = self.describe(binding);
        if unwrap(&binding.value).is_some() {
            let found = self.closure(&binding.value, binding.annotation.as_ref(), pos)?;
            for (target, mutable) in found {
                self.loans.push(Loan {
                    holder: binding.name.clone(),
                    target,
                    mutable,
                });
            }
        } else {
            let carried = self.evaluate(&binding.value, (self.depth, lent), pos)?;
            for (target, mutable) in carried {
                self.loans.push(Loan {
                    holder: binding.name.clone(),
                    target,
                    mutable,
                });
            }
        }
        self.vars.insert(
            binding.name.clone(),
            Entry {
                mutable: binding.mutable,
                writable: binding.mutable || lent,
                copyable,
                lent,
                nominal,
                depth: self.depth,
                ..Entry::default()
            },
        );
        Ok(())
    }

    pub(crate) fn mutate(&self, target: &Expression, pos: (usize, usize)) -> Result<(), Finding> {
        let Some((name, entry)) = root(target).and_then(|n| self.vars.get(&n).map(|e| (n, e)))
        else {
            return Ok(());
        };
        if entry.moved {
            return Err(Finding {
                code: Code::Moved,
                line: pos.0,
                column: pos.1,
            });
        }
        if !entry.mutable && !entry.writable {
            return Err(Finding {
                code: Code::Mutable,
                line: pos.0,
                column: pos.1,
            });
        }
        self.conflict(&name, true, pos)
    }

    pub(crate) fn conflict(
        &self,
        target: &str,
        mutable: bool,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        if self
            .loans
            .iter()
            .any(|loan| loan.target == target && (mutable || loan.mutable))
        {
            return Err(Finding {
                code: self.code(),
                line: pos.0,
                column: pos.1,
            });
        }
        Ok(())
    }

    pub(crate) fn consume(&mut self, expr: &Expression) -> Result<(), Finding> {
        if let Expression::Word { text, line, column } = expr {
            return self.transfer(text, (*line, *column));
        }
        self.read(expr)
    }

    pub(crate) fn transfer(&mut self, name: &str, pos: (usize, usize)) -> Result<(), Finding> {
        let Some(entry) = self.vars.get(name) else {
            return Ok(());
        };
        if entry.moved {
            return Err(Finding {
                code: Code::Moved,
                line: pos.0,
                column: pos.1,
            });
        }
        let copy = entry.copyable;
        self.conflict(name, !copy, pos)?;
        if !copy && let Some(slot) = self.vars.get_mut(name) {
            slot.moved = true;
        }
        Ok(())
    }
}
