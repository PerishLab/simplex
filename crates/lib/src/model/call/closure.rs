use super::capture::captures;
use crate::code::{Code, Finding};
use crate::model::Table;
use crate::model::borrow::{contains, root, source};
use crate::model::fiber::mentions;
use crate::model::flow::{Entry, Flow};
use crate::model::infer::sam;
use crate::tree::{Expression, Spec};

pub(crate) fn unwrap(expr: &Expression) -> Option<(Option<bool>, &Expression, (usize, usize))> {
    match expr {
        Expression::Function { inputs, .. } => {
            let pos = inputs.first().map_or((1, 1), |p| (p.line, p.column));
            Some((None, expr, pos))
        }
        Expression::Borrow {
            mutable,
            target,
            line,
            column,
        } if matches!(target.as_ref(), Expression::Function { .. }) => {
            Some((Some(*mutable), target.as_ref(), (*line, *column)))
        }
        _ => None,
    }
}

impl<'a> Flow<'a> {
    pub(crate) fn closure(
        &mut self,
        expr: &Expression,
        expected: Option<&Spec>,
        pos: (usize, usize),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let Some((borrowed, _, fpos)) = unwrap(expr) else {
            return Ok(Vec::new());
        };
        let allow = permit(borrowed, expected, fpos)?;
        let target = expected.and_then(|s| sam::resolve(self.table, s, pos).ok().flatten());
        self.bodycheck(expr, allow, target.as_ref(), fpos)
    }

    pub(super) fn closurewith(
        &mut self,
        expr: &Expression,
        allow: bool,
        pos: (usize, usize),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let Some((borrowed, _, fpos)) = unwrap(expr) else {
            return Ok(Vec::new());
        };
        let mutable = allow && borrowed != Some(false);
        self.bodycheck(expr, mutable, None, if fpos.0 > 0 { fpos } else { pos })
    }

    fn bodycheck(
        &mut self,
        expr: &Expression,
        allow: bool,
        target: Option<&sam::Target>,
        pos: (usize, usize),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let Some((_, func, _)) = unwrap(expr) else {
            return Ok(Vec::new());
        };
        let Expression::Function {
            asynchronous,
            inputs,
            body,
            ..
        } = func
        else {
            return Ok(Vec::new());
        };
        let mut vars = self.vars.clone();
        if !allow {
            for entry in vars.values_mut() {
                entry.mutable = false;
                entry.writable = false;
                entry.lent = false;
            }
        }
        let depth = self.depth + 1;
        for (index, param) in inputs.iter().enumerate() {
            let spec = param
                .annotation
                .as_ref()
                .or_else(|| target.and_then(|t| t.inputs.get(index)));
            let mut item = slot(self.table, spec);
            item.depth = depth;
            vars.insert(param.name.clone(), item);
        }
        let mut child = Flow {
            table: self.table,
            asynchronous: self.asynchronous || *asynchronous,
            vars,
            loans: self.loans.clone(),
            depth,
        };
        child.body(body)?;
        let found = captures(self.table, &self.vars, func);
        for (name, mutates) in &found {
            if self.vars.get(name).is_some_and(|e| e.moved) {
                return Err(Finding {
                    code: Code::Moved,
                    line: pos.0,
                    column: pos.1,
                });
            }
            self.conflict(name, *mutates, pos)?;
        }
        Ok(found)
    }

    pub(crate) fn loaned(&self, expr: &Expression) -> Vec<(String, bool)> {
        match expr {
            Expression::Word { text, .. } => self.held(text),
            Expression::Group(inner) | Expression::Try(inner) => self.loaned(inner),
            Expression::Borrow {
                mutable, target, ..
            } => root(target)
                .into_iter()
                .map(|item| (item, *mutable))
                .collect(),
            Expression::Call {
                callee, arguments, ..
            } => self.called(callee, arguments),
            _ => Vec::new(),
        }
    }

    pub(super) fn held(&self, holder: &str) -> Vec<(String, bool)> {
        self.loans
            .iter()
            .filter(|loan| loan.holder == holder)
            .map(|loan| (loan.target.clone(), loan.mutable))
            .collect()
    }

    fn called(&self, callee: &Expression, arguments: &[Expression]) -> Vec<(String, bool)> {
        let Some((flag, receiver, inputs)) = self.retained(callee) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Expression::Member { base, .. } = callee
            && let Some(name) = root(base)
        {
            out.extend(self.held(&name));
            if let Some(mutable) = receiver {
                out.push((name, mutable));
            }
        }
        for (index, arg) in arguments.iter().enumerate() {
            self.argloans(
                arg,
                (flag, inputs.get(index).and_then(Option::as_ref)),
                &mut out,
            );
        }
        out
    }

    fn argloans(
        &self,
        arg: &Expression,
        meta: (bool, Option<&Spec>),
        out: &mut Vec<(String, bool)>,
    ) {
        if let Some((_, func, _)) = unwrap(arg) {
            out.extend(captures(self.table, &self.vars, func));
            return;
        }
        let Some(name) = source(arg) else {
            return;
        };
        out.extend(self.held(&name));
        let borrowed = match (arg, meta.1) {
            (Expression::Borrow { mutable, .. }, _) => Some(*mutable),
            (_, Some(Spec::Borrow { mutable, .. })) => Some(*mutable),
            (_, None) => Some(meta.0),
            _ => None,
        };
        if let Some(mutable) = borrowed {
            out.push((name, mutable));
        }
    }

    fn retained(&self, mut callee: &Expression) -> Option<(bool, Option<bool>, Vec<Option<Spec>>)> {
        while let Expression::Group(inner) = callee {
            callee = inner;
        }
        let (sig, skip) = match callee {
            Expression::Word { text, .. } => (self.table.functions.get(text)?.clone(), 0usize),
            Expression::Member { base, field, .. } => {
                let owner = root(base).and_then(|r| self.vars.get(&r)?.nominal.as_deref())?;
                self.lookup(owner, field)?
            }
            _ => return None,
        };
        let receiver = if skip == 1 {
            match sig.inputs.first().and_then(Option::as_ref) {
                Some(Spec::Borrow { mutable, .. }) => Some(*mutable),
                _ => None,
            }
        } else {
            None
        };
        let inputs: Vec<Option<Spec>> = sig.inputs.iter().skip(skip).cloned().collect();
        if sig.asynchronous {
            let write = sig
                .inputs
                .iter()
                .flatten()
                .any(|s| matches!(s, Spec::Borrow { mutable: true, .. }));
            return Some((write, receiver, inputs));
        }
        match sig.output.as_ref()? {
            Spec::Borrow { mutable, .. } => Some((*mutable, receiver, inputs)),
            spec if contains(spec) => Some((false, receiver, inputs)),
            _ => None,
        }
    }
}

fn permit(
    borrowed: Option<bool>,
    expected: Option<&Spec>,
    pos: (usize, usize),
) -> Result<bool, Finding> {
    match expected {
        Some(Spec::Borrow { mutable: true, .. }) => {
            if borrowed == Some(false) {
                return Err(Finding {
                    code: Code::Mutable,
                    line: pos.0,
                    column: pos.1,
                });
            }
            Ok(true)
        }
        Some(_) => Ok(false),
        None => Ok(borrowed.unwrap_or(false)),
    }
}

fn slot(table: &Table, spec: Option<&Spec>) -> Entry {
    let Some(spec) = spec else {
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
