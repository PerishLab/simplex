use super::yields::{collect, merge};
use crate::code::Finding;
use crate::model::Signature;
use crate::model::borrow::root;
use crate::model::flow::Flow;
use crate::tree::{Branch, Dispatch, Expression, Loop, Outcome, Partition, Spec};

pub(super) struct Receiver<'b> {
    pub(super) sig: Signature,
    pub(super) offset: usize,
    pub(super) base: &'b Expression,
    pub(super) name: String,
}

impl<'a> Flow<'a> {
    pub(super) fn receiver(
        &mut self,
        mut callee: &Expression,
        pos: (usize, usize),
        active: &mut Vec<(String, bool)>,
    ) -> Result<(Option<Signature>, usize), Finding> {
        while let Expression::Group(inner) = callee {
            callee = inner;
        }
        if let Expression::Word { text, .. } = callee {
            return Ok((self.table.functions.get(text).cloned(), 0));
        }
        if let Some(found) = self.resolved(callee) {
            self.bindself(&found, pos, active)?;
            return Ok((Some(found.sig), found.offset));
        }
        self.read(callee)?;
        Ok((None, 0))
    }

    fn resolved<'b>(&self, callee: &'b Expression) -> Option<Receiver<'b>> {
        let Expression::Member { base, field, .. } = callee else {
            return None;
        };
        let name = root(base)?;
        let owner = self.vars.get(&name)?.nominal.as_deref()?;
        let (sig, offset) = self.lookup(owner, field)?;
        Some(Receiver {
            sig,
            offset,
            base: base.as_ref(),
            name,
        })
    }

    fn bindself(
        &mut self,
        found: &Receiver<'_>,
        pos: (usize, usize),
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        if found.offset == 0 {
            self.borrow(false, found.base, pos)?;
            self.overlap(active, &found.name, false, pos)?;
            active.push((found.name.clone(), false));
            return Ok(());
        }
        match found.sig.inputs.first().and_then(Option::as_ref) {
            Some(Spec::Borrow { mutable, .. }) => {
                self.borrow(*mutable, found.base, pos)?;
                self.overlap(active, &found.name, *mutable, pos)?;
                active.push((found.name.clone(), *mutable));
            }
            _ => {
                self.overlap(active, &found.name, true, pos)?;
                self.transfer(&found.name, pos)?;
                active.push((found.name.clone(), true));
            }
        }
        Ok(())
    }

    pub(super) fn lookup(&self, owner: &str, field: &str) -> Option<(Signature, usize)> {
        if let Some(sig) = self.table.method(owner, field) {
            return Some((sig.clone(), 1));
        }
        let contract = self.table.interfaces.get(&self.table.resolve(owner))?;
        let req = contract.methods.iter().find(|m| m.name == field)?;
        let offset = usize::from(req.inputs.first().is_some_and(|p| p.name == "self"));
        let sig = Signature {
            asynchronous: req.asynchronous,
            generics: Vec::new(),
            inputs: req.inputs.iter().map(|p| p.annotation.clone()).collect(),
            output: req.output.clone(),
        };
        Some((sig, offset))
    }

    pub(crate) fn repetition(&mut self, kind: &Loop) -> Result<(), Finding> {
        match kind {
            Loop::Block(block) => self.block(block),
            Loop::Switch(dispatch) => self.dispatch(dispatch),
            Loop::Bucket(partition) => self.partition(partition),
        }
    }

    pub(crate) fn dispatch(&mut self, dispatch: &Dispatch) -> Result<(), Finding> {
        self.read(&dispatch.subject)?;
        self.arms(&dispatch.arms)
    }

    pub(crate) fn partition(&mut self, partition: &Partition) -> Result<(), Finding> {
        if let Some(subject) = &partition.subject {
            self.read(subject)?;
        }
        self.arms(&partition.arms)
    }

    fn arms(&mut self, arms: &[Branch]) -> Result<(), Finding> {
        let before = self.vars.clone();
        let pinned = self.loans.len();
        let mut merged = before.clone();
        let mut added = Vec::new();
        for arm in arms {
            let mut branch = self.clone();
            branch.vars.clone_from(&before);
            match &arm.outcome {
                Outcome::Value(expr) | Outcome::Break(Some(expr)) => branch.consume(expr)?,
                Outcome::Block(block) => branch.block(block)?,
                Outcome::Break(None) | Outcome::Continue => {}
            }
            merge(&mut merged, &branch.vars);
            collect(
                &self.vars,
                &mut added,
                branch.loans.into_iter().skip(pinned),
            );
        }
        self.vars = merged;
        self.loans.extend(added);
        Ok(())
    }
}
