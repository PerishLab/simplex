use crate::model::Table;
use crate::model::borrow::root;
use crate::model::flow::Entry;
use crate::tree::{
    Block, Body, Branch, Dispatch, Expression, Item, Loop, Outcome, Partition, Pattern, Spec,
    Statement,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn captures(
    table: &Table,
    outer: &BTreeMap<String, Entry>,
    expr: &Expression,
) -> Vec<(String, bool)> {
    let Expression::Function { inputs, body, .. } = expr else {
        return Vec::new();
    };
    let mut walker = Walker {
        table,
        outer,
        found: BTreeMap::new(),
    };
    let shadowed: BTreeSet<String> = inputs.iter().map(|p| p.name.clone()).collect();
    walker.body(body, &shadowed);
    walker.found.into_iter().collect()
}

struct Walker<'a> {
    table: &'a Table,
    outer: &'a BTreeMap<String, Entry>,
    found: BTreeMap<String, bool>,
}

impl<'a> Walker<'a> {
    fn record(&mut self, name: &str, mutable: bool, shadowed: &BTreeSet<String>) {
        if !shadowed.contains(name) && self.outer.contains_key(name) {
            let entry = self.found.entry(name.to_owned()).or_insert(false);
            *entry = *entry || mutable;
        }
    }

    fn body(&mut self, body: &Body, shadowed: &BTreeSet<String>) {
        match body {
            Body::Block(block) => self.block(block, shadowed),
            Body::Switch(d) => self.dispatch(d, shadowed),
            Body::Bucket(p) => self.partition(p, shadowed),
            Body::Loop(k) => self.repetition(k, shadowed),
        }
    }

    fn block(&mut self, block: &Block, shadowed: &BTreeSet<String>) {
        self.items(&block.items, shadowed);
    }

    fn items(&mut self, list: &[Item], shadowed: &BTreeSet<String>) {
        let mut local = shadowed.clone();
        for item in list {
            self.statement(&item.statement, &mut local);
        }
    }

    fn statement(&mut self, stmt: &Statement, local: &mut BTreeSet<String>) {
        match stmt {
            Statement::Bind(b) => {
                self.expr(&b.value, local);
                local.insert(b.name.clone());
            }
            Statement::Assign { target, value, .. } => {
                if let Some(name) = root(target) {
                    self.record(&name, true, local);
                }
                self.expr(value, local);
            }
            Statement::For {
                item: name,
                source,
                body,
                ..
            } => {
                self.expr(source, local);
                let mut inner = local.clone();
                inner.insert(name.clone());
                self.block(body, &inner);
            }
            Statement::Loop(kind) => self.repetition(kind, local),
            Statement::Evaluate(expr) => self.expr(expr, local),
            _ => {}
        }
    }

    fn repetition(&mut self, kind: &Loop, shadowed: &BTreeSet<String>) {
        match kind {
            Loop::Block(block) => self.block(block, shadowed),
            Loop::Switch(d) => self.dispatch(d, shadowed),
            Loop::Bucket(p) => self.partition(p, shadowed),
        }
    }

    fn dispatch(&mut self, d: &Dispatch, shadowed: &BTreeSet<String>) {
        self.expr(&d.subject, shadowed);
        self.arms(&d.arms, shadowed);
    }

    fn partition(&mut self, p: &Partition, shadowed: &BTreeSet<String>) {
        if let Some(sub) = &p.subject {
            self.expr(sub, shadowed);
        }
        self.arms(&p.arms, shadowed);
    }

    fn arms(&mut self, arms: &[Branch], shadowed: &BTreeSet<String>) {
        for arm in arms {
            self.pattern(&arm.pattern, shadowed);
            match &arm.outcome {
                Outcome::Value(e) | Outcome::Break(Some(e)) => self.expr(e, shadowed),
                Outcome::Block(b) => self.block(b, shadowed),
                Outcome::Break(None) | Outcome::Continue => {}
            }
        }
    }

    fn pattern(&mut self, pat: &Pattern, shadowed: &BTreeSet<String>) {
        match pat {
            Pattern::Wildcard => {}
            Pattern::Choices(list) => {
                for expr in list {
                    self.expr(expr, shadowed);
                }
            }
            Pattern::Range { start, end } => {
                self.expr(start, shadowed);
                self.expr(end, shadowed);
            }
            Pattern::Predicate(expr) => self.expr(expr, shadowed),
        }
    }

    fn expr(&mut self, expr: &Expression, shadowed: &BTreeSet<String>) {
        match expr {
            Expression::Word { text, .. } => self.record(text, false, shadowed),
            Expression::Group(inner) | Expression::Try(inner) => self.expr(inner, shadowed),
            Expression::Unary { operand, .. } => self.expr(operand, shadowed),
            Expression::List { items, .. } => {
                for item in items {
                    self.expr(item, shadowed);
                }
            }
            Expression::Borrow {
                mutable, target, ..
            } => {
                if let Some(name) = root(target) {
                    self.record(&name, *mutable, shadowed);
                }
                self.expr(target, shadowed);
            }
            Expression::Index {
                base, start, limit, ..
            } => {
                self.expr(base, shadowed);
                self.expr(start, shadowed);
                if let Some(end) = limit {
                    self.expr(end, shadowed);
                }
            }
            Expression::Binary { left, right, .. } => {
                self.expr(left, shadowed);
                self.expr(right, shadowed);
            }
            Expression::Member { base, .. } => self.expr(base, shadowed),
            Expression::Call {
                callee, arguments, ..
            } => self.called(callee, arguments, shadowed),
            Expression::Meta(block) => self.block(block, shadowed),
            Expression::Record { fields, .. } => {
                for field in fields {
                    self.expr(&field.value, shadowed);
                }
            }
            Expression::Switch(d) => self.dispatch(d, shadowed),
            Expression::Bucket(p) => self.partition(p, shadowed),
            Expression::Loop(k) => self.repetition(k, shadowed),
            Expression::Function { inputs, body, .. } => {
                let mut inner = shadowed.clone();
                for param in inputs {
                    inner.insert(param.name.clone());
                }
                self.body(body, &inner);
            }
            _ => {}
        }
    }

    fn called(&mut self, callee: &Expression, args: &[Expression], shadowed: &BTreeSet<String>) {
        if let Some(name) = self.mutated(callee) {
            self.record(&name, true, shadowed);
        }
        self.expr(callee, shadowed);
        for arg in args {
            self.expr(arg, shadowed);
        }
    }

    fn mutated(&self, callee: &Expression) -> Option<String> {
        let Expression::Member { base, field, .. } = callee else {
            return None;
        };
        let name = root(base)?;
        let owner = self.outer.get(&name)?.nominal.as_deref()?;
        let first = self.firstparam(owner, field)?;
        matches!(first, Spec::Borrow { mutable: true, .. }).then_some(name)
    }

    fn firstparam(&self, owner: &str, field: &str) -> Option<&Spec> {
        if let Some(sig) = self.table.method(owner, field) {
            return sig.inputs.first().and_then(Option::as_ref);
        }
        let contract = self.table.interfaces.get(&self.table.resolve(owner))?;
        let req = contract.methods.iter().find(|m| m.name == field)?;
        req.inputs.first()?.annotation.as_ref()
    }
}

pub(crate) fn reads(expr: &Expression) -> Vec<(String, (usize, usize))> {
    let mut out = Vec::new();
    collect(expr, &mut out);
    out
}

fn collect(expr: &Expression, out: &mut Vec<(String, (usize, usize))>) {
    match expr {
        Expression::Word { text, line, column } => out.push((text.clone(), (*line, *column))),
        Expression::Group(inner)
        | Expression::Try(inner)
        | Expression::Unary { operand: inner, .. }
        | Expression::Borrow { target: inner, .. }
        | Expression::Member { base: inner, .. } => collect(inner, out),
        Expression::List { items, .. } => {
            for item in items {
                collect(item, out);
            }
        }
        Expression::Index {
            base, start, limit, ..
        } => {
            collect(base, out);
            collect(start, out);
            if let Some(end) = limit {
                collect(end, out);
            }
        }
        Expression::Binary { left, right, .. } => {
            collect(left, out);
            collect(right, out);
        }
        Expression::Call {
            callee, arguments, ..
        } => {
            collect(callee, out);
            for arg in arguments {
                collect(arg, out);
            }
        }
        Expression::Record { fields, .. } => {
            for field in fields {
                collect(&field.value, out);
            }
        }
        _ => {}
    }
}
