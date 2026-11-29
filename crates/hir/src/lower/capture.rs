use crate::front::numeric::encode;
use crate::layout::Type;
use crate::lower::engine::Engine;
use simplex::tree::{
    Block, Body, Branch, Dispatch, Expression, Loop, Outcome, Partition, Pattern, Spec, Statement,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn captures(
    engine: &Engine<'_>,
    outer: &BTreeMap<String, (Type, bool)>,
    node: &Expression,
) -> Vec<(String, bool)> {
    let Expression::Function { inputs, body, .. } = node else {
        return Vec::new();
    };
    let mut walker = Walker {
        engine,
        outer,
        found: BTreeMap::new(),
    };
    let shadowed: BTreeSet<String> = inputs.iter().map(|p| p.name.clone()).collect();
    walker.body(body, &shadowed);
    walker.found.into_iter().collect()
}

struct Walker<'b, 'a> {
    engine: &'b Engine<'a>,
    outer: &'b BTreeMap<String, (Type, bool)>,
    found: BTreeMap<String, bool>,
}

impl<'b, 'a> Walker<'b, 'a> {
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
        let mut local = shadowed.clone();
        for item in &block.items {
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
                self.expr(target, local);
                self.expr(value, local);
            }
            Statement::For {
                item, source, body, ..
            } => {
                self.expr(source, local);
                let mut inner = local.clone();
                inner.insert(item.clone());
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
            let mut inner = shadowed.clone();
            if let Pattern::Choices(list) = &arm.pattern {
                bindings(list, &mut inner);
            }
            match &arm.outcome {
                Outcome::Value(e) | Outcome::Break(Some(e)) => self.expr(e, &inner),
                Outcome::Block(b) => self.block(b, &inner),
                Outcome::Break(None) | Outcome::Continue => {}
            }
        }
    }

    fn pattern(&mut self, pat: &Pattern, shadowed: &BTreeSet<String>) {
        match pat {
            Pattern::Wildcard => {}
            Pattern::Choices(list) => self.choices(list, shadowed),
            Pattern::Range { start, end } => {
                self.expr(start, shadowed);
                self.expr(end, shadowed);
            }
            Pattern::Predicate(expr) => self.expr(expr, shadowed),
        }
    }

    fn choices(&mut self, list: &[Expression], shadowed: &BTreeSet<String>) {
        for expr in list {
            if !matches!(expr, Expression::Call { .. }) {
                self.expr(expr, shadowed);
            }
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
        let (kind, _) = self.outer.get(&name)?;
        let inner = match kind {
            Type::Pointer(sub) => sub.as_ref(),
            other => other,
        };
        if let Type::Trait(tname) = inner {
            return tname.starts_with("var$").then_some(name);
        }
        let raw = encode(inner);
        let (_, sname, _) =
            self.engine
                .typing
                .owner(&raw)
                .cloned()
                .unwrap_or((String::new(), raw, Vec::new()));
        let hit = self.engine.world.claims.iter().find_map(|c| {
            let (_, sraw) = self.engine.world.subject(c);
            if sraw != sname {
                return None;
            }
            let iface = self.engine.world.interfaces.get(&c.target)?;
            let req = iface.methods.iter().find(|m| m.name == *field)?;
            req.inputs.first()?.annotation.as_ref()
        })?;
        matches!(hit, Spec::Borrow { mutable: true, .. }).then_some(name)
    }
}

fn bindings(choices: &[Expression], local: &mut BTreeSet<String>) {
    for expr in choices {
        let Expression::Call { arguments, .. } = expr else {
            continue;
        };
        for arg in arguments {
            if let Expression::Word { text, .. } = arg {
                local.insert(text.clone());
            }
        }
    }
}

fn root(mut expr: &Expression) -> Option<String> {
    loop {
        match expr {
            Expression::Word { text, .. } => return Some(text.clone()),
            Expression::Group(inner) | Expression::Borrow { target: inner, .. } => expr = inner,
            Expression::Member { base, .. } | Expression::Index { base, .. } => expr = base,
            _ => return None,
        }
    }
}
