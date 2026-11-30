use crate::code::{Code, Finding};
use crate::model::check::{Scope, Type};
use crate::tree::Expression;

impl Scope<'_> {
    pub(super) fn filled(
        &mut self,
        callee: &Expression,
        args: &[Expression],
        pos: (usize, usize),
    ) -> Result<Option<Type>, Finding> {
        let Expression::Member {
            base,
            field,
            generics,
            ..
        } = callee
        else {
            return Ok(None);
        };
        if field != "filled"
            || !matches!(base.as_ref(), Expression::Word { text, .. } if text == "List")
        {
            return Ok(None);
        }
        let error = Finding {
            code: Code::Coercion,
            line: pos.0,
            column: pos.1,
        };
        let [count, value] = args else {
            return Err(error);
        };
        let count = self.infer(count)?;
        let element = self.infer(value)?;
        let size = matches!(count, Type::Integer | Type::Unknown)
            || matches!(count, Type::Scalar(name) if name == "usize");
        let scalar = match &element {
            Type::Scalar(name) => name != "Text" && name != "Bytes",
            Type::Integer | Type::Float | Type::Unknown => true,
            _ => false,
        };
        if !size || !scalar || !generics.is_empty() {
            return Err(error);
        }
        Ok(Some(Type::List(Box::new(element))))
    }
}
