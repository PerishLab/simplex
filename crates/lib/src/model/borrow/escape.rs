use super::{contains, root, source};
use crate::code::{Code, Finding};
use crate::model::Table;
use crate::tree::{Body, Branch, Expression, Item, Loop, Outcome, Parameter, Spec, Statement};
use std::collections::BTreeSet;

struct Checker<'a> {
    table: &'a Table,
    sources: BTreeSet<String>,
}

pub(super) fn check(
    table: &Table,
    inputs: &[Parameter],
    body: &Body,
    pos: (usize, usize),
) -> Result<(), Finding> {
    let sources: BTreeSet<String> = inputs
        .iter()
        .filter(|param| param.annotation.as_ref().is_some_and(contains))
        .map(|param| param.name.clone())
        .collect();
    if sources.is_empty() {
        return Err(fault(pos));
    }
    Checker { table, sources }.body(body)
}

impl<'a> Checker<'a> {
    fn body(&self, body: &Body) -> Result<(), Finding> {
        match body {
            Body::Block(block) => self.tail(&block.items),
            Body::Switch(dispatch) => self.branches(&dispatch.arms),
            Body::Bucket(partition) => self.branches(&partition.arms),
            Body::Loop(kind) => self.looped(kind),
        }
    }

    fn looped(&self, kind: &Loop) -> Result<(), Finding> {
        match kind {
            Loop::Switch(dispatch) => self.branches(&dispatch.arms),
            Loop::Bucket(partition) => self.branches(&partition.arms),
            Loop::Block(block) => {
                for item in &block.items {
                    self.breaks(&item.statement)?;
                }
                Ok(())
            }
        }
    }

    fn breaks(&self, stmt: &Statement) -> Result<(), Finding> {
        match stmt {
            Statement::Evaluate(expr) | Statement::Assign { value: expr, .. } => {
                self.breakexpr(expr)
            }
            Statement::Bind(b) => self.breakexpr(&b.value),
            Statement::For { body, .. } => self.looped(&Loop::Block(body.clone())),
            _ => Ok(()),
        }
    }

    fn breakexpr(&self, expr: &Expression) -> Result<(), Finding> {
        match peel(expr) {
            Expression::Switch(d) => self.breakarms(&d.arms),
            Expression::Bucket(p) => self.breakarms(&p.arms),
            _ => Ok(()),
        }
    }

    fn breakarms(&self, arms: &[Branch]) -> Result<(), Finding> {
        for arm in arms {
            match &arm.outcome {
                Outcome::Break(Some(expr)) => self.rooted(expr, (arm.line, arm.column))?,
                Outcome::Value(expr) => self.breakexpr(expr)?,
                Outcome::Block(block) => self.looped(&Loop::Block(block.clone()))?,
                Outcome::Break(None) | Outcome::Continue => {}
            }
        }
        Ok(())
    }

    fn tail(&self, items: &[Item]) -> Result<(), Finding> {
        let Some(last) = items.last() else {
            return Ok(());
        };
        match &last.statement {
            Statement::Loop(kind) => self.looped(kind),
            Statement::Evaluate(expr) => self.rooted(expr, (last.line, last.column)),
            _ => Ok(()),
        }
    }

    fn branches(&self, arms: &[Branch]) -> Result<(), Finding> {
        for arm in arms {
            self.outcome(&arm.outcome, (arm.line, arm.column))?;
        }
        Ok(())
    }

    fn outcome(&self, out: &Outcome, pos: (usize, usize)) -> Result<(), Finding> {
        match out {
            Outcome::Value(expr) | Outcome::Break(Some(expr)) => self.rooted(expr, pos),
            Outcome::Block(block) => self.tail(&block.items),
            Outcome::Break(None) | Outcome::Continue => Ok(()),
        }
    }

    fn rooted(&self, expr: &Expression, pos: (usize, usize)) -> Result<(), Finding> {
        let inner = peel(expr);
        match inner {
            Expression::Function { .. } => Err(fault(pos)),
            Expression::Borrow { target, .. } => self.borrowed(target, pos),
            Expression::Switch(d) => self.branches(&d.arms),
            Expression::Bucket(p) => self.branches(&p.arms),
            Expression::Loop(k) => self.looped(k),
            Expression::Call {
                callee, arguments, ..
            } => self.called(callee, arguments, pos),
            _ => self.origin(inner, pos),
        }
    }

    fn borrowed(&self, target: &Expression, pos: (usize, usize)) -> Result<(), Finding> {
        let inner = peel(target);
        if matches!(inner, Expression::Function { .. }) {
            return Err(fault(pos));
        }
        if let Some(name) = root(inner)
            && !self.sources.contains(&name)
        {
            return Err(fault(pos));
        }
        Ok(())
    }

    fn called(
        &self,
        callee: &Expression,
        arguments: &[Expression],
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        let specs = self.params(callee);
        let mut checked = false;
        for (index, arg) in arguments.iter().enumerate() {
            let expected = specs
                .as_ref()
                .and_then(|list| list.get(index))
                .and_then(Option::as_ref);
            let direct = lambda(arg) || matches!(peel(arg), Expression::Borrow { .. });
            if direct || expected.is_some_and(contains) {
                self.rooted(arg, pos)?;
                checked = true;
            }
        }
        if let Expression::Member { base, .. } = callee {
            self.rooted(base, pos)?;
            checked = true;
        }
        if !checked
            && let Some(origin) = arguments.iter().find_map(source)
            && !self.sources.contains(&origin)
        {
            return Err(fault(pos));
        }
        Ok(())
    }

    fn params(&self, callee: &Expression) -> Option<Vec<Option<Spec>>> {
        if let Expression::Word { text, .. } = peel(callee) {
            return Some(self.table.functions.get(text)?.inputs.clone());
        }
        None
    }

    fn origin(&self, expr: &Expression, pos: (usize, usize)) -> Result<(), Finding> {
        if let Some(origin) = source(expr)
            && !self.sources.contains(&origin)
        {
            return Err(fault(pos));
        }
        Ok(())
    }
}

fn peel(mut expr: &Expression) -> &Expression {
    while let Expression::Group(next) | Expression::Try(next) = expr {
        expr = next;
    }
    expr
}

fn lambda(expr: &Expression) -> bool {
    match peel(expr) {
        Expression::Function { .. } => true,
        Expression::Borrow { target, .. } => lambda(target),
        _ => false,
    }
}

fn fault(pos: (usize, usize)) -> Finding {
    Finding {
        code: Code::Escape,
        line: pos.0,
        column: pos.1,
    }
}
