use crate::layout::Type;
use crate::lower::frame::Frame;
use crate::tree::Expression;
use simplex::tree as syntax;

impl Frame<'_, '_> {
    pub(crate) fn filled(
        &mut self,
        args: &[syntax::Expression],
        expected: Option<&Type>,
        pos: (usize, usize),
    ) -> Option<(Expression, Type)> {
        let [count, initial] = args else {
            return None;
        };
        let (count, width) = self.expr(count, Some(&Type::Unsigned(8)));
        let element = match expected {
            Some(Type::List(element)) => Some(element.as_ref()),
            _ => None,
        };
        let (initial, element) = self.expr(initial, element);
        if width != Type::Unsigned(8)
            || !matches!(
                element,
                Type::Bool | Type::Signed(_) | Type::Unsigned(_) | Type::Float(_)
            )
        {
            self.engine.record(simplex::Code::Coercion, pos);
            return Some((Expression::Void, Type::Void));
        }
        let kind = Type::List(Box::new(element.clone()));
        Some((
            Expression::Buffer {
                count: Box::new(count),
                initial: Some(Box::new(initial)),
                element,
                kind: kind.clone(),
            },
            kind,
        ))
    }
}
