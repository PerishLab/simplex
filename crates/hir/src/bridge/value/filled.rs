use crate::bridge::builder::Builder;
use crate::bridge::types::{BOOL, WIDE};
use crate::tree::Expression;
use simplex_ir::{Binary, Cast, Operation, Target, Terminator, Type};

fn target(block: u32, arguments: Vec<u32>) -> Target {
    Target { block, arguments }
}

impl Builder<'_, '_> {
    pub(super) fn filled(
        &mut self,
        count: &Expression,
        initial: &Expression,
        element: &crate::Type,
    ) -> u32 {
        let count = self.wide(count);
        let initial = self.expression(initial);
        let stride = element.footprint(&self.unit.catalog).size.max(1);
        let capacity = self.integer(i128::from((i64::MAX as u64 - 4095) / stride), WIDE);
        let one = self.integer(1, WIDE);
        let less = self.arithmetic(Binary::Sub, count, one);
        let valid = self.arithmetic(Binary::Lt, less, capacity);
        let empty = self.zero(&crate::Type::List(Box::new(element.clone())));
        let reserve = self.block(Vec::new());
        let result = self.fresh();
        let done = self.block(vec![(result, Type::Pair)]);
        self.choose(valid, target(reserve, vec![]), target(done, vec![empty]));
        self.activate(reserve, true);
        let stride = self.integer(i128::from(stride), WIDE);
        let bytes = self.arithmetic(Binary::Mul, count, stride);
        let data = self.allocate(bytes);
        let address = self.emit(
            WIDE,
            Operation::Cast {
                op: Cast::Bitcast,
                value: data,
                from: Type::Pointer,
                kind: WIDE,
            },
        );
        let lower = self.arithmetic(Binary::Sub, address, one);
        let ceiling = self.integer(i128::from(i64::MAX), WIDE);
        let live = self.arithmetic(Binary::Lt, lower, ceiling);
        let pair = self.emit(
            Type::Pair,
            Operation::Pair {
                low: data,
                high: count,
            },
        );
        let position = self.fresh();
        let fill = self.block(vec![(position, WIDE)]);
        let zero = self.integer(0, WIDE);
        self.choose(live, target(fill, vec![zero]), target(done, vec![empty]));
        self.activate(fill, true);
        let slot = self.advance(data, position);
        self.store(slot, initial, element);
        let next = self.arithmetic(Binary::Add, position, stride);
        let more = self.arithmetic(Binary::Lt, next, bytes);
        self.choose(more, target(fill, vec![next]), target(done, vec![pair]));
        self.activate(done, true);
        result
    }

    fn arithmetic(&mut self, op: Binary, left: u32, right: u32) -> u32 {
        let kind = if op == Binary::Lt { BOOL } else { WIDE };
        self.emit(
            kind,
            Operation::Binary {
                op,
                left,
                right,
                kind: WIDE,
            },
        )
    }

    fn choose(&mut self, condition: u32, truthy: Target, falsy: Target) {
        self.terminate(Terminator::Branch {
            condition,
            truthy,
            falsy,
        });
    }
}
