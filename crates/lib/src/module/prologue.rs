use crate::code::{Code, Finding};
use crate::tree::{Item, Program, Statement};
use std::collections::BTreeMap;

pub(crate) fn verify(program: &Program) -> Result<(), Finding> {
    let mut imports: BTreeMap<&str, bool> = BTreeMap::new();
    for item in &program.items {
        step(item, &mut imports)?;
    }
    Ok(())
}

fn step<'a>(item: &'a Item, imports: &mut BTreeMap<&'a str, bool>) -> Result<(), Finding> {
    if let Statement::Import(imp) = &item.statement {
        if imports.insert(imp.name.as_str(), imp.dynamic).is_some() {
            return Err(fault(imp.dynamic, (item.line, item.column)));
        }
        return Ok(());
    }
    if let Some(name) = declared(&item.statement)
        && let Some(dynamic) = imports.get(name)
    {
        return Err(fault(*dynamic, (item.line, item.column)));
    }
    Ok(())
}

fn fault(dynamic: bool, pos: (usize, usize)) -> Finding {
    Finding {
        code: if dynamic {
            Code::Boundary
        } else {
            Code::Import
        },
        line: pos.0,
        column: pos.1,
    }
}

fn declared(stmt: &Statement) -> Option<&str> {
    match stmt {
        Statement::Bind(b) => Some(&b.name),
        Statement::Extern(e) => Some(&e.name),
        Statement::Struct(s) => Some(&s.name),
        Statement::Enum(e) => Some(&e.name),
        Statement::Interface(c) => Some(&c.name),
        Statement::Alias(a) => Some(&a.name),
        _ => None,
    }
}
