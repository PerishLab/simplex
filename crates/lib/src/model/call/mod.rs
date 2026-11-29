mod breaks;
mod capture;
mod closure;
mod dispatch;
mod shape;
mod yields;

pub(crate) use closure::unwrap;

use self::capture::reads;
use super::borrow::root;
use super::flow::Flow;
use crate::code::{Code, Finding};
use crate::tree::{Expression, Spec};

impl<'a> Flow<'a> {
    pub(crate) fn read(&mut self, expr: &Expression) -> Result<(), Finding> {
        if let Some((_, _, pos)) = unwrap(expr) {
            self.closure(expr, None, pos)?;
            return Ok(());
        }
        match expr {
            Expression::Word { text, line, column } => self.inspect(text, (*line, *column)),
            Expression::Group(inner) | Expression::Try(inner) => self.consume(inner),
            Expression::List { items, .. } => self.listed(items),
            Expression::Unary { operand, .. } => self.read(operand),
            Expression::Borrow {
                mutable,
                target,
                line,
                column,
            } => self.borrow(*mutable, target, (*line, *column)),
            Expression::Index {
                base, start, limit, ..
            } => {
                self.read(base)?;
                self.read(start)?;
                limit.as_deref().map_or(Ok(()), |end| self.read(end))
            }
            Expression::Binary { left, right, .. } => {
                self.read(left)?;
                self.read(right)
            }
            Expression::Member { base, field, .. } => {
                if field == "await" {
                    self.consume(base)
                } else {
                    self.read(base)
                }
            }
            Expression::Call { .. } => self.call(expr),
            Expression::Meta(block) => self.block(block),
            Expression::Record { fields, .. } => {
                for field in fields {
                    self.consume(&field.value)?;
                }
                Ok(())
            }
            Expression::Switch(dispatch) => self.dispatch(dispatch),
            Expression::Bucket(partition) => self.partition(partition),
            Expression::Loop(kind) => self.repetition(kind),
            _ => Ok(()),
        }
    }

    fn listed(&mut self, items: &[Expression]) -> Result<(), Finding> {
        let mut active: Vec<(String, bool)> = Vec::new();
        for item in items {
            if matches!(item, Expression::Call { .. }) {
                self.invoke(item, &mut active)?;
            } else {
                self.consume(item)?;
            }
        }
        Ok(())
    }

    pub(crate) fn inspect(&self, name: &str, pos: (usize, usize)) -> Result<(), Finding> {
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
        self.conflict(name, false, pos)
    }

    pub(crate) fn borrow(
        &mut self,
        mutable: bool,
        target: &Expression,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        if let Expression::Index { start, limit, .. } = target {
            self.read(start)?;
            if let Some(end) = limit {
                self.read(end)?;
            }
        }
        let Some(name) = root(target) else {
            return self.read(target);
        };
        let Some(entry) = self.vars.get(&name) else {
            return Ok(());
        };
        if entry.moved {
            return Err(Finding {
                code: Code::Moved,
                line: pos.0,
                column: pos.1,
            });
        }
        if mutable && !entry.mutable && !entry.writable {
            return Err(Finding {
                code: Code::Mutable,
                line: pos.0,
                column: pos.1,
            });
        }
        self.conflict(&name, mutable, pos)
    }

    fn call(&mut self, expr: &Expression) -> Result<(), Finding> {
        let mut active: Vec<(String, bool)> = Vec::new();
        self.invoke(expr, &mut active)
    }

    fn invoke(
        &mut self,
        expr: &Expression,
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        let Expression::Call {
            callee,
            arguments,
            line,
            column,
            ..
        } = expr
        else {
            return Ok(());
        };
        let (sig, offset) = self.receiver(callee, (*line, *column), active)?;
        for (index, arg) in arguments.iter().enumerate() {
            let expected = sig
                .as_ref()
                .and_then(|s| s.inputs.get(index + offset))
                .and_then(Option::as_ref);
            self.argument(arg, expected, active)?;
        }
        Ok(())
    }

    fn argument(
        &mut self,
        mut arg: &Expression,
        expected: Option<&Spec>,
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        while let Expression::Group(inner) = arg {
            arg = inner;
        }
        if let Some((_, _, pos)) = unwrap(arg) {
            let found = self.closure(arg, expected, pos)?;
            for (name, mutates) in found {
                self.overlap(active, &name, mutates, pos)?;
                active.push((name, mutates));
            }
            return Ok(());
        }
        if let Expression::Borrow {
            mutable,
            target,
            line,
            column,
        } = arg
        {
            return self.borrowed((*mutable, target, (*line, *column)), expected, active);
        }
        if let Expression::Word { text, line, column } = arg
            && let Some(Spec::Borrow { mutable, .. }) = expected
            && self.vars.get(text).is_some_and(|e| e.lent)
        {
            let pos = (*line, *column);
            self.inspect(text, pos)?;
            self.conflict(text, *mutable, pos)?;
            self.overlap(active, text, *mutable, pos)?;
            active.push((text.clone(), *mutable));
            self.carry(text, pos, active)?;
            return Ok(());
        }
        self.direct(arg, active)
    }

    fn carry(
        &self,
        holder: &str,
        pos: (usize, usize),
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        for (target, mutable) in self.held(holder) {
            self.overlap(active, &target, mutable, pos)?;
            active.push((target, mutable));
        }
        Ok(())
    }

    fn borrowed(
        &mut self,
        item: (bool, &Expression, (usize, usize)),
        expected: Option<&Spec>,
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        let (mutable, target, pos) = item;
        if matches!(expected, Some(Spec::Borrow { mutable: true, .. })) && !mutable {
            return Err(Finding {
                code: Code::Mutable,
                line: pos.0,
                column: pos.1,
            });
        }
        self.borrow(mutable, target, pos)?;
        if let Some(name) = root(target) {
            self.overlap(active, &name, mutable, pos)?;
            active.push((name, mutable));
        }
        Ok(())
    }

    fn direct(
        &mut self,
        arg: &Expression,
        active: &mut Vec<(String, bool)>,
    ) -> Result<(), Finding> {
        if let Expression::Word { text, line, column } = arg {
            let moving = self.vars.get(text).is_some_and(|e| !e.copyable);
            if self.vars.get(text).is_some_and(|e| e.moved) {
                return Err(Finding {
                    code: Code::Moved,
                    line: *line,
                    column: *column,
                });
            }
            self.overlap(active, text, moving, (*line, *column))?;
            self.carry(text, (*line, *column), active)?;
            self.consume(arg)?;
            active.push((text.clone(), moving));
            return Ok(());
        }
        for (name, pos) in reads(arg) {
            if self.vars.contains_key(&name) {
                self.overlap(active, &name, false, pos)?;
                active.push((name, false));
            }
        }
        self.consume(arg)
    }

    pub(super) fn overlap(
        &self,
        active: &[(String, bool)],
        target: &str,
        mutable: bool,
        pos: (usize, usize),
    ) -> Result<(), Finding> {
        if active
            .iter()
            .any(|(name, write)| name == target && (mutable || *write))
        {
            return Err(Finding {
                code: self.code(),
                line: pos.0,
                column: pos.1,
            });
        }
        Ok(())
    }
}
