use super::Printer;
use crate::tree::{Import, Item, Statement};

impl Printer {
    pub(crate) fn program(&mut self, list: &[Item]) {
        let split = list
            .iter()
            .take_while(|item| matches!(item.statement, Statement::Import(_)))
            .count();
        if split == 0 {
            self.items(list);
            return;
        }
        let mut statics: Vec<&Import> = Vec::new();
        let mut dynamics: Vec<&Import> = Vec::new();
        for item in &list[..split] {
            if let Statement::Import(imp) = &item.statement {
                if imp.dynamic {
                    dynamics.push(imp);
                } else {
                    statics.push(imp);
                }
            }
        }
        statics.sort_by_key(|imp| dotted(imp));
        dynamics.sort_by_key(|imp| dotted(imp));
        let mut emitted = false;
        for imp in statics.into_iter().chain(dynamics) {
            if emitted {
                self.out.push('\n');
            }
            self.imported(imp);
            emitted = true;
        }
        let rest = &list[split..];
        if !rest.is_empty() {
            self.out.push_str("\n\n");
            self.items(rest);
        }
    }
}

fn dotted(imp: &Import) -> String {
    imp.path.join(".")
}
