use crate::front::types::{Map, Typing};
use crate::layout::{Arm, Field, Footprint, Layout, Tagged, Type};
use simplex::tree::{Enumeration, Generic, Structure};

impl<'a> Typing<'a> {
    pub fn origin(&mut self) -> Type {
        let key = String::from("Origin");
        self.catalog.records.entry(key.clone()).or_insert_with(|| {
            let slice = Type::Slice(Box::new(Type::Unsigned(1)));
            Layout {
                name: key.clone(),
                footprint: Footprint::aggregate(64, 8),
                fields: vec![
                    field("package", 0, slice.clone()),
                    field("module", 16, slice.clone()),
                    field("file", 32, slice),
                    field("line", 48, Type::Unsigned(8)),
                    field("column", 56, Type::Unsigned(8)),
                ],
            }
        });
        Type::Record(key)
    }

    pub fn structure(&mut self, key: &str, owner: &str, def: &Structure, args: &[Type]) -> Layout {
        let local = zip(&def.generics, args);
        let (mut offset, mut align, mut fields) = (0u64, 1u64, Vec::new());
        for slot in &def.fields {
            let kind = self.resolve(owner, &slot.spec, &local);
            let fp = kind.footprint(&self.catalog);
            let step = fp.align.max(1);
            offset = pad(offset, step);
            fields.push(field(&slot.name, offset, kind));
            offset += fp.size;
            align = align.max(step);
        }
        let size = match offset {
            0 => 0,
            _ => pad(offset, align),
        };
        Layout {
            name: key.to_owned(),
            footprint: Footprint::aggregate(size, align),
            fields,
        }
    }

    pub fn choice(&mut self, owner: &str, name: &str, args: &[Type]) -> Option<Type> {
        let pair = (owner.to_owned(), name.to_owned());
        let enums = &self.world.enums;
        let def = enums.get(&pair).cloned()?;
        let key = self.label(owner, name, args);
        if !self.catalog.choices.contains_key(&key) {
            self.owners.insert(
                key.clone(),
                (owner.to_owned(), name.to_owned(), args.to_vec()),
            );
            let tagged = self.enumeration(&key, owner, &def, args);
            self.catalog.choices.insert(key.clone(), tagged);
        }
        Some(Type::Choice(key))
    }

    fn enumeration(&mut self, key: &str, owner: &str, def: &Enumeration, args: &[Type]) -> Tagged {
        let local = zip(&def.generics, args);
        if def.variants.iter().all(|v| v.payloads.is_empty()) {
            let fp = match def.variants.is_empty() {
                true => Footprint::VOID,
                false => Footprint::scalar(1),
            };
            let arms = def
                .variants
                .iter()
                .enumerate()
                .map(|(i, v)| Arm {
                    name: v.name.clone(),
                    tag: i as u64,
                    payloads: Vec::new(),
                })
                .collect();
            return Tagged {
                name: key.to_owned(),
                discriminant: 1,
                footprint: fp,
                arms,
            };
        }
        self.payloads(key, owner, def, &local)
    }

    fn payloads(&mut self, key: &str, owner: &str, def: &Enumeration, local: &Map) -> Tagged {
        let (mut largest, mut align, mut arms) = (1u64, 1u64, Vec::new());
        for (idx, variant) in def.variants.iter().enumerate() {
            let (mut offset, mut payloads) = (1u64, Vec::new());
            for (pos, spec) in variant.payloads.iter().enumerate() {
                let kind = self.resolve(owner, spec, local);
                let fp = kind.footprint(&self.catalog);
                let step = fp.align.max(1);
                offset = pad(offset, step);
                payloads.push(field(&pos.to_string(), offset, kind));
                offset += fp.size;
                align = align.max(step);
            }
            largest = largest.max(offset);
            arms.push(Arm {
                name: variant.name.clone(),
                tag: idx as u64,
                payloads,
            });
        }
        Tagged {
            name: key.to_owned(),
            discriminant: 1,
            footprint: Footprint::aggregate(pad(largest, align), align),
            arms,
        }
    }
}

pub fn field(name: &str, offset: u64, kind: Type) -> Field {
    Field {
        name: name.to_owned(),
        offset,
        kind,
    }
}

fn zip(generics: &[Generic], args: &[Type]) -> Map {
    generics
        .iter()
        .zip(args)
        .map(|(g, t)| (g.name.clone(), t.clone()))
        .collect()
}

pub fn pad(offset: u64, align: u64) -> u64 {
    let step = align.max(1);
    (offset + step - 1) & !(step - 1)
}
