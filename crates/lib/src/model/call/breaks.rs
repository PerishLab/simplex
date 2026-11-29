use super::yields::{collect, merge};
use crate::code::Finding;
use crate::model::flow::{Entry, Flow, Loan};
use crate::tree::{Binding, Block, Branch, Expression, Item, Outcome, Statement};

impl<'a> Flow<'a> {
    pub(super) fn yieldbreaks(
        &mut self,
        block: &Block,
        bounds: (usize, bool),
    ) -> Result<Vec<(String, bool)>, Finding> {
        let mut inner = self.clone();
        inner.depth = self.depth + 1;
        let pinned = inner.loans.len();
        let mut carried = Vec::new();
        for (index, item) in block.items.iter().enumerate() {
            inner.prune(&block.items[index..], pinned);
            carried.extend(inner.breakstmt(item, bounds)?);
        }
        merge(&mut self.vars, &inner.vars);
        collect(
            &self.vars,
            &mut self.loans,
            inner.loans.into_iter().skip(pinned),
        );
        Ok(carried)
    }

    fn breakstmt(
        &mut self,
        item: &Item,
        bounds: (usize, bool),
    ) -> Result<Vec<(String, bool)>, Finding> {
        match &item.statement {
            Statement::Evaluate(expr) => self.breakexpr(expr, bounds, false),
            Statement::Bind(binding) => self.breakbind(binding, bounds, (item.line, item.column)),
            Statement::Assign { target, value, .. } => {
                if hasbreak(value) {
                    let found = self.breakexpr(value, bounds, false)?;
                    self.mutate(target, (item.line, item.column))?;
                    return Ok(found);
                }
                self.statement(item)?;
                Ok(Vec::new())
            }
            Statement::For {
                item: name,
                source,
                body,
                ..
            } => {
                self.read(source)?;
                let mut inner = self.clone();
                inner.depth = self.depth + 1;
                let pinned = inner.loans.len();
                let slot = Entry {
                    copyable: true,
                    depth: inner.depth,
                    ..Entry::default()
                };
                inner.vars.insert(name.clone(), slot);
                let found = inner.yieldbreaks(body, bounds)?;
                collect(
                    &self.vars,
                    &mut self.loans,
                    inner.loans.into_iter().skip(pinned),
                );
                Ok(found)
            }
            _ => {
                self.statement(item)?;
                Ok(Vec::new())
            }
        }
    }

    fn breakbind(
        &mut self,
        binding: &Binding,
        bounds: (usize, bool),
        pos: (usize, usize),
    ) -> Result<Vec<(String, bool)>, Finding> {
        if !hasbreak(&binding.value) {
            self.statement(&Item {
                statement: Statement::Bind(binding.clone()),
                blank: false,
                line: pos.0,
                column: pos.1,
            })?;
            return Ok(Vec::new());
        }
        let lent = self.inherited(&binding.value);
        let (copyable, nominal) = self.describe(binding);
        let found = self.breakexpr(&binding.value, bounds, true)?;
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
        Ok(found)
    }

    fn breakexpr(
        &mut self,
        expr: &Expression,
        bounds: (usize, bool),
        bound: bool,
    ) -> Result<Vec<(String, bool)>, Finding> {
        match expr {
            Expression::Group(inner) | Expression::Try(inner) => {
                self.breakexpr(inner, bounds, bound)
            }
            Expression::Switch(d) => {
                self.read(&d.subject)?;
                self.breakarms(&d.arms, bounds, bound)
            }
            Expression::Bucket(p) => {
                if let Some(sub) = &p.subject {
                    self.read(sub)?;
                }
                self.breakarms(&p.arms, bounds, bound)
            }
            _ => {
                self.consume(expr)?;
                Ok(Vec::new())
            }
        }
    }

    fn breakarms(
        &mut self,
        arms: &[Branch],
        bounds: (usize, bool),
        bound: bool,
    ) -> Result<Vec<(String, bool)>, Finding> {
        let before = self.vars.clone();
        let pinned = self.loans.len();
        let mut merged = before.clone();
        let mut added: Vec<Loan> = Vec::new();
        let mut carried = Vec::new();
        for arm in arms {
            let mut branch = self.clone();
            branch.vars.clone_from(&before);
            let pos = (arm.line, arm.column);
            let found = match &arm.outcome {
                Outcome::Break(Some(expr)) => branch.evaluate(expr, bounds, pos)?,
                Outcome::Value(expr) if hasbreak(expr) => branch.breakexpr(expr, bounds, bound)?,
                Outcome::Value(expr) => {
                    branch.consume(expr)?;
                    Vec::new()
                }
                Outcome::Block(block) => branch.yieldbreaks(block, bounds)?,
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
}

fn hasbreak(expr: &Expression) -> bool {
    match expr {
        Expression::Group(inner) | Expression::Try(inner) => hasbreak(inner),
        Expression::Switch(d) => armbreaks(&d.arms),
        Expression::Bucket(p) => armbreaks(&p.arms),
        _ => false,
    }
}

fn armbreaks(arms: &[Branch]) -> bool {
    arms.iter().any(|arm| match &arm.outcome {
        Outcome::Break(Some(_)) => true,
        Outcome::Value(e) => hasbreak(e),
        Outcome::Block(b) => blockbreaks(b),
        _ => false,
    })
}

fn blockbreaks(block: &Block) -> bool {
    block.items.iter().any(|item| match &item.statement {
        Statement::Evaluate(e) | Statement::Assign { value: e, .. } => hasbreak(e),
        Statement::Bind(b) => hasbreak(&b.value),
        Statement::For { body, .. } => blockbreaks(body),
        _ => false,
    })
}
