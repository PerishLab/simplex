use crate::front::types::{field, pad};
use crate::layout::{Footprint, Layout, Type};
use crate::lower::frame::Frame;
use crate::tree::{Expression, Statement};
use simplex::tree as syntax;
use std::collections::BTreeMap;

pub(super) type Visible = BTreeMap<String, (Type, bool)>;

pub(super) struct Plan {
    pub(super) ekind: Type,
    pub(super) pkind: Type,
    pub(super) subject: String,
    pub(super) setup: Statement,
    pub(super) prologue: Vec<Statement>,
    pub(super) indirect: BTreeMap<String, (String, Type)>,
    pub(super) locals: Vec<(String, Type)>,
}

struct Entry {
    name: String,
    offset: u64,
    okind: Type,
    fkind: Type,
    byptr: bool,
}

impl<'b, 'a> Frame<'b, 'a> {
    pub(super) fn visible(&self) -> Visible {
        let mut out = BTreeMap::new();
        for (name, (_, kind)) in &self.indirect {
            out.insert(name.clone(), (kind.clone(), true));
        }
        for scope in &self.scopes {
            for slot in scope {
                let writable = slot.mutable || matches!(slot.kind, Type::Pointer(_));
                out.insert(slot.name.clone(), (slot.kind.clone(), writable));
            }
        }
        out
    }

    pub(super) fn environment(
        &mut self,
        id: &str,
        local: &str,
        ctx: (&Visible, &[(String, bool)]),
        pos: (usize, usize),
    ) -> Plan {
        let (outer, caps) = ctx;
        if caps.is_empty() {
            let ekind = Type::Unsigned(8);
            let pkind = Type::Pointer(Box::new(ekind.clone()));
            return Plan {
                ekind: ekind.clone(),
                pkind,
                subject: String::from("unit"),
                setup: Statement::Bind {
                    name: local.to_owned(),
                    mutable: false,
                    kind: ekind,
                    value: Expression::Int(0, Type::Unsigned(8)),
                },
                prologue: Vec::new(),
                indirect: BTreeMap::new(),
                locals: Vec::new(),
            };
        }
        let (ns, module) = self.engine.coords(&self.stem);
        let ename = format!("sam$env${ns}${module}${id}");
        let (mut offset, mut align) = (0u64, 1u64);
        let (mut fields, mut inits, mut entries) = (Vec::new(), Vec::new(), Vec::new());
        for (name, mutated) in caps {
            let (okind, _) = outer.get(name).cloned().unwrap_or((Type::Signed(8), false));
            let noncopy = !self.engine.copyable(&self.stem, &okind);
            let byptr = !matches!(okind, Type::Pointer(_)) && (*mutated || noncopy);
            let fkind = match byptr {
                true => Type::Pointer(Box::new(okind.clone())),
                false => okind.clone(),
            };
            let fp = fkind.footprint(&self.engine.typing.catalog);
            let step = fp.align.max(1);
            offset = pad(offset, step);
            let word = syntax::Expression::Word {
                text: name.clone(),
                line: pos.0,
                column: pos.1,
            };
            let (place, _) = self.place(&word);
            let init = match byptr {
                true => Expression::Borrow {
                    mutable: *mutated,
                    target: Box::new(place),
                    kind: fkind.clone(),
                },
                false => place,
            };
            fields.push(field(name, offset, fkind.clone()));
            inits.push((name.clone(), init));
            entries.push(Entry {
                name: name.clone(),
                offset,
                okind,
                fkind,
                byptr,
            });
            offset += fp.size;
            align = align.max(step);
        }
        let size = match offset {
            0 => 0,
            _ => pad(offset, align),
        };
        self.engine.typing.catalog.records.insert(
            ename.clone(),
            Layout {
                name: ename.clone(),
                footprint: Footprint::aggregate(size, align),
                fields,
            },
        );
        let ekind = Type::Record(ename.clone());
        let pkind = Type::Pointer(Box::new(ekind.clone()));
        let (prologue, indirect, locals) = unpack(&ekind, &pkind, entries);
        Plan {
            ekind: ekind.clone(),
            pkind,
            subject: ename.clone(),
            setup: Statement::Bind {
                name: local.to_owned(),
                mutable: false,
                kind: ekind.clone(),
                value: Expression::Record {
                    name: ename,
                    fields: inits,
                    kind: ekind,
                },
            },
            prologue,
            indirect,
            locals,
        }
    }
}

type Unpacked = (
    Vec<Statement>,
    BTreeMap<String, (String, Type)>,
    Vec<(String, Type)>,
);

fn unpack(ekind: &Type, pkind: &Type, entries: Vec<Entry>) -> Unpacked {
    let (mut prologue, mut indirect, mut locals) = (Vec::new(), BTreeMap::new(), Vec::new());
    for item in entries {
        let base = Expression::Load {
            pointer: Box::new(Expression::Local(String::from("$env"), pkind.clone())),
            kind: ekind.clone(),
        };
        let proj = Expression::Field {
            base: Box::new(base),
            name: item.name.clone(),
            offset: item.offset,
            kind: item.fkind.clone(),
        };
        if item.byptr {
            let cptr = format!("$cap${}", item.name);
            prologue.push(Statement::Bind {
                name: cptr.clone(),
                mutable: false,
                kind: item.fkind.clone(),
                value: proj,
            });
            locals.push((cptr.clone(), item.fkind));
            indirect.insert(item.name, (cptr, item.okind));
        } else {
            prologue.push(Statement::Bind {
                name: item.name.clone(),
                mutable: false,
                kind: item.fkind.clone(),
                value: proj,
            });
            locals.push((item.name, item.fkind));
        }
    }
    (prologue, indirect, locals)
}
