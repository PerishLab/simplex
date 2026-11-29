use super::closure::unwrap;
use crate::code::{Code, Finding};
use crate::model::borrow::root;
use crate::model::flow::{Entry, Flow, Loan};
use crate::tree::{Block, Branch, Expression, Loop, Outcome, Statement};
use std::collections::BTreeMap;

impl<'a> Flow<'a> {
    pub(crate) fn assign(
        &mut self,
        target: &Expression,
        value: &Expression,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        let owner = root(target);
        let depth = owner
            .as_deref()
            .and_then(|n| self.vars.get(n))
            .map(|e| e.depth);
        let allow = owner
            .as_deref()
            .and_then(|n| self.vars.get(n))
            .is_some_and(|e| e.lent);
        let limit = depth.unwrap_or(self.depth);
        let carried = self.evaluate(value, (limit, allow), pos)?;
        self.mutate(target, pos)?;
        if let Some(holder) = owner {
            for (name, mutable) in carried {
                self.loans.push(Loan {
                    holder: holder.clone(),
                    target: name,
                    mutable,
                });
            }
        }
        Ok(())
    }

    pub(crate) fn evaluate(
        &mut self,
        expr: &Expression,
        bounds: (usize, bool),
        pos: (usize, usize),
    ) -> Result<Vec<(String, bool)>, Finding> {
        if unwrap(expr).is_some() {
            let carried = self.closurewith(expr, bounds.1, pos)?;
            self.confined(expr, &carried, bounds.0, pos)?;
            return Ok(carried);
        }
        match expr {
            Expression::Group(inner) | Expression::Try(inner) => self.evaluate(inner, bounds, pos),
            Expression::Switch(dispatch) => {
                self.read(&dispatch.subject)?;
                self.yieldarms(&dispatch.arms, bounds)
            }
            Expression::Bucket(partition) => {
                if let Some(subject) = &partition.subject {
                    self.read(subject)?;
                }
                self.yieldarms(&partition.arms, bounds)
            }
            Expression::Loop(kind) => self.yieldloop(kind, bounds),
            _ => {
                let carried = self.loaned(expr);
                self.consume(expr)?;
                self.confined(expr, &carried, bounds.0, pos)?;
                Ok(carried)
            }
        }
    }

    fn yieldloop(
        &mut self,
        kind: &Loop,
        bounds: (usize, bool),
    ) -> Result<Vec<(String, bool)>, Finding> {
        match kind {
            Loop::Switch(dispatch) => {
                self.read(&dispatch.subject)?;
                self.yieldarms(&dispatch.arms, bounds)
            }
            Loop::Bucket(partition) => {
                if let Some(subject) = &partition.subject {
                    self.read(subject)?;
                }
                self.yieldarms(&partition.arms, bounds)
            }
            Loop::Block(block) => self.yieldbreaks(block, bounds),
        }
    }

    fn yieldarms(
        &mut self,
        arms: &[Branch],
        bounds: (usize, bool),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let before = self.vars.clone();
        let pinned = self.loans.len();
        let mut merged = before.clone();
        let mut added = Vec::new();
        let mut carried = Vec::new();
        for arm in arms {
            let mut branch = self.clone();
            branch.vars.clone_from(&before);
            let pos = (arm.line, arm.column);
            let found = match &arm.outcome {
                Outcome::Value(expr) | Outcome::Break(Some(expr)) => {
                    branch.evaluate(expr, bounds, pos)?
                }
                Outcome::Block(block) => branch.yieldblock(block, bounds)?,
                Outcome::Break(None) | Outcome::Continue => Vec::new(),
            };
            carried.extend(found);
            merge(&mut merged, &branch.vars);
            collect(
                &self.vars,
                &mut added,
                branch.loans.into_iter().skip(pinned),
            );
        }
        self.vars = merged;
        self.loans.extend(added);
        Ok(carried)
    }

    fn yieldblock(
        &mut self,
        block: &Block,
        bounds: (usize, bool),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let mut inner = self.clone();
        inner.depth = self.depth + 1;
        let pinned = inner.loans.len();
        let mut carried = Vec::new();
        let last = block.items.len().saturating_sub(1);
        for (index, item) in block.items.iter().enumerate() {
            inner.prune(&block.items[index..], pinned);
            if index == last
                && let Statement::Evaluate(expr) = &item.statement
            {
                carried = inner.evaluate(expr, bounds, (item.line, item.column))?;
            } else {
                inner.statement(item)?;
            }
        }
        merge(&mut self.vars, &inner.vars);
        collect(
            &self.vars,
            &mut self.loans,
            inner.loans.into_iter().skip(pinned),
        );
        Ok(carried)
    }

    fn confined(
        &self,
        value: &Expression,
        carried: &[(String, bool)],
        limit: usize,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        if unwrap(value).is_some() && self.depth > limit {
            return Err(Finding {
                code: Code::Escape,
                line: pos.0,
                column: pos.1,
            });
        }
        for (name, _) in carried {
            if self.vars.get(name).is_some_and(|e| e.depth > limit) {
                return Err(Finding {
                    code: Code::Escape,
                    line: pos.0,
                    column: pos.1,
                });
            }
        }
        Ok(())
    }
}

pub(super) fn merge(target: &mut BTreeMap<String, Entry>, source: &BTreeMap<String, Entry>) {
    for (name, state) in source {
        if state.moved
            && let Some(slot) = target.get_mut(name)
        {
            slot.moved = true;
        }
    }
}

pub(super) fn collect(
    outer: &BTreeMap<String, Entry>,
    target: &mut Vec<Loan>,
    loans: impl Iterator<Item = Loan>,
) {
    for loan in loans {
        if outer.contains_key(&loan.holder) && !target.contains(&loan) {
            target.push(loan);
        }
    }
}
