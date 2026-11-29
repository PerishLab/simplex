use crate::model::borrow::root;
use crate::model::fiber::{mentions, spawns};
use crate::model::flow::Flow;
use crate::tree::{Binding, Branch, Expression, Item, Loop, Outcome, Spec, Statement};
use std::collections::BTreeMap;

type Meta = (bool, Option<String>, bool);

impl<'a> Flow<'a> {
    pub(crate) fn inherited(&self, expr: &Expression) -> bool {
        self.shape(expr, &BTreeMap::new()).2
    }

    pub(crate) fn describe(&self, binding: &Binding) -> (bool, Option<String>) {
        let (copyable, nominal, _) = self.bindshape(binding, &BTreeMap::new());
        (copyable, nominal)
    }

    fn bindshape(&self, binding: &Binding, local: &BTreeMap<String, Meta>) -> Meta {
        if let Some(spec) = &binding.annotation {
            return (
                !mentions(spec) && self.table.copyable(spec),
                self.table.nominal(spec),
                matches!(spec, Spec::Borrow { mutable: true, .. }),
            );
        }
        if spawns(self.table, &binding.value) {
            return (false, None, false);
        }
        self.shape(&binding.value, local)
    }

    fn shape(&self, expr: &Expression, local: &BTreeMap<String, Meta>) -> Meta {
        match expr {
            Expression::Group(inner) | Expression::Try(inner) => self.shape(inner, local),
            Expression::Word { text, .. } => local.get(text).cloned().unwrap_or_else(|| {
                self.vars.get(text).map_or((true, None, false), |e| {
                    (e.copyable, e.nominal.clone(), e.lent)
                })
            }),
            Expression::Record {
                module: None, name, ..
            } => {
                let resolved = self.table.resolve(name);
                (self.table.copies.contains(&resolved), Some(resolved), false)
            }
            Expression::Borrow {
                mutable, target, ..
            } => {
                let owner = root(target).and_then(|r| {
                    local
                        .get(&r)
                        .and_then(|m| m.1.clone())
                        .or_else(|| self.vars.get(&r)?.nominal.clone())
                });
                (!*mutable, owner, *mutable)
            }
            Expression::Switch(dispatch) => self.armshapes(&dispatch.arms, local),
            Expression::Bucket(partition) => self.armshapes(&partition.arms, local),
            Expression::Loop(kind) => self.loopshape(kind, local),
            _ => (true, None, false),
        }
    }

    fn armshapes(&self, arms: &[Branch], local: &BTreeMap<String, Meta>) -> Meta {
        let mut copyable = true;
        let mut nominal = None;
        let mut lent = false;
        for arm in arms {
            let (c, n, l) = self.outshape(&arm.outcome, local);
            copyable = copyable && c;
            if nominal.is_none() {
                nominal = n;
            }
            lent = lent || l;
        }
        (copyable, nominal, lent)
    }

    fn outshape(&self, out: &Outcome, local: &BTreeMap<String, Meta>) -> Meta {
        match out {
            Outcome::Value(expr) | Outcome::Break(Some(expr)) => self.shape(expr, local),
            Outcome::Block(block) => self.tailshape(&block.items, local),
            Outcome::Break(None) | Outcome::Continue => (true, None, false),
        }
    }

    fn tailshape(&self, items: &[Item], local: &BTreeMap<String, Meta>) -> Meta {
        let mut scoped = local.clone();
        for item in items {
            if let Statement::Bind(binding) = &item.statement {
                let meta = self.bindshape(binding, &scoped);
                scoped.insert(binding.name.clone(), meta);
            }
        }
        items
            .last()
            .and_then(|item| match &item.statement {
                Statement::Evaluate(expr) => Some(self.shape(expr, &scoped)),
                _ => None,
            })
            .unwrap_or((true, None, false))
    }

    fn loopshape(&self, kind: &Loop, local: &BTreeMap<String, Meta>) -> Meta {
        match kind {
            Loop::Switch(d) => self.armshapes(&d.arms, local),
            Loop::Bucket(p) => self.armshapes(&p.arms, local),
            Loop::Block(block) => self.blockshape(&block.items, local),
        }
    }

    fn blockshape(&self, items: &[Item], local: &BTreeMap<String, Meta>) -> Meta {
        let mut scoped = local.clone();
        for item in items {
            if let Some(found) = self.stepshape(&item.statement, &mut scoped) {
                return found;
            }
        }
        (true, None, false)
    }

    fn stepshape(&self, stmt: &Statement, scoped: &mut BTreeMap<String, Meta>) -> Option<Meta> {
        match stmt {
            Statement::Bind(binding) => {
                let meta = self.bindshape(binding, scoped);
                if let Some(found) = self.exprbreak(&binding.value, scoped) {
                    return Some(found);
                }
                scoped.insert(binding.name.clone(), meta);
                None
            }
            Statement::Evaluate(expr) | Statement::Assign { value: expr, .. } => {
                self.exprbreak(expr, scoped)
            }
            _ => None,
        }
    }

    fn exprbreak(&self, expr: &Expression, local: &BTreeMap<String, Meta>) -> Option<Meta> {
        match expr {
            Expression::Group(inner) | Expression::Try(inner) => self.exprbreak(inner, local),
            Expression::Switch(d) => Some(self.armshapes(&d.arms, local)),
            Expression::Bucket(p) => Some(self.armshapes(&p.arms, local)),
            _ => None,
        }
    }
}
