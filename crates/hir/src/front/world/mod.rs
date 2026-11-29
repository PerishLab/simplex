mod claim;
pub mod shape;

pub use claim::Claim;
pub use shape::{Shape, Shapes};

use crate::front::loader::{Bundle, Meta, Source};
use crate::front::scan::placeholders;
use crate::layout::Mangle;
use simplex::tree::{
    Alias, Binding, Contract, Enumeration, External, Item, Spec, Statement, Structure,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub struct World {
    pub order: Vec<String>,
    pub files: BTreeMap<String, String>,
    pub meta: BTreeMap<String, Meta>,
    pub imports: BTreeMap<(String, String), (String, bool)>,
    pub structs: BTreeMap<(String, String), Structure>,
    pub enums: BTreeMap<(String, String), Enumeration>,
    pub interfaces: BTreeMap<(String, String), Contract>,
    pub aliases: BTreeMap<(String, String), Alias>,
    pub bindings: BTreeMap<(String, String), Binding>,
    pub externals: BTreeMap<(String, String), External>,
    pub claims: Vec<Claim>,
    pub copies: BTreeSet<(String, String)>,
    pub callers: BTreeSet<(String, String)>,
    pub dynamics: Vec<(String, String)>,
    pub libraries: BTreeMap<String, String>,
    pub programs: BTreeMap<String, Vec<Item>>,
}

impl World {
    pub fn build(bundle: &Bundle) -> Self {
        let mut world = Self::default();
        for (key, shared) in &bundle.shared {
            world.dynamics.push((key.clone(), shared.library.clone()));
            world
                .libraries
                .insert(shared.entry.key.clone(), shared.library.clone());
            world.attach(&shared.entry, false);
            world.ingest(&shared.entry, true, true);
            for sup in &shared.support {
                if sup.meta.ns == shared.entry.meta.ns {
                    world
                        .libraries
                        .insert(sup.key.clone(), shared.library.clone());
                }
                world.attach(sup, false);
                world.ingest(sup, true, false);
            }
        }
        for source in &bundle.units {
            world
                .claims
                .retain(|c| !(c.linked && c.module == source.key));
            world.order.push(source.key.clone());
            world.files.insert(source.key.clone(), source.file.clone());
            world.attach(source, true);
            world
                .programs
                .insert(source.key.clone(), source.program.items.clone());
            world.ingest(source, false, true);
        }
        for stem in world.order.clone() {
            if let Some(items) = world.programs.get(&stem).cloned() {
                placeholders(&mut world, &stem, &items);
            }
        }
        world.finalize();
        world
    }

    fn attach(&mut self, source: &Source, overwrite: bool) {
        if overwrite {
            self.meta.insert(source.key.clone(), source.meta.clone());
        } else {
            self.meta
                .entry(source.key.clone())
                .or_insert_with(|| source.meta.clone());
        }
        for (alias, target) in &source.imports {
            self.imports
                .insert((source.key.clone(), alias.clone()), target.clone());
        }
    }

    fn ingest(&mut self, source: &Source, linked: bool, values: bool) {
        for item in &source.program.items {
            self.register(&source.key, &item.statement, (linked, values));
        }
    }

    fn register(&mut self, stem: &str, stmt: &Statement, mode: (bool, bool)) {
        let (linked, values) = mode;
        let key = |name: &String| (stem.to_owned(), name.clone());
        match stmt {
            Statement::Import(imp) => {
                let pair = (stem.to_owned(), imp.name.clone());
                self.imports.entry(pair).or_insert_with(|| {
                    let leaf = imp.path.last().cloned().unwrap_or_else(|| imp.name.clone());
                    (leaf, imp.dynamic)
                });
            }
            Statement::Struct(s) => {
                self.derives(stem, &s.name, &s.decorators, linked);
                self.structs.insert(key(&s.name), s.clone());
            }
            Statement::Enum(e) => {
                self.derives(stem, &e.name, &e.decorators, linked);
                self.enums.insert(key(&e.name), e.clone());
            }
            Statement::Interface(c) => {
                self.interfaces.insert(key(&c.name), c.clone());
            }
            Statement::Alias(a) => {
                self.aliases.insert(key(&a.name), a.clone());
            }
            Statement::Bind(b) if values => self.binding(stem, b, linked),
            Statement::Extern(ext) if !linked => {
                self.externals.insert(key(&ext.name), ext.clone());
            }
            Statement::Conform(conf) => self.conform(stem, conf, linked),
            _ => {}
        }
    }

    fn binding(&mut self, stem: &str, b: &Binding, linked: bool) {
        let key = (stem.to_owned(), b.name.clone());
        if b.decorators
            .iter()
            .any(|d| d.module.is_none() && d.name == "caller")
        {
            self.callers.insert(key.clone());
        }
        if !linked || b.dynamic {
            self.bindings.insert(key, b.clone());
        }
    }

    pub fn coords<'a>(&'a self, fallback: &'a str, key: &'a str) -> (&'a str, &'a str) {
        match self.meta.get(key) {
            Some(meta) => (&meta.ns, &meta.module),
            None => (fallback, key),
        }
    }

    pub fn symbol(&self, fallback: &str, key: &str, name: &str) -> String {
        let (ns, module) = self.coords(fallback, key);
        Mangle::symbol(ns, module, name)
    }

    pub fn table(&self, fallback: &str, key: &str, subject: &str, contract: &str) -> String {
        let (ns, module) = self.coords(fallback, key);
        Mangle::table(ns, module, subject, contract)
    }

    pub fn folder<'a>(&'a self, fallback: &'a Path, key: &str) -> (&'a Path, bool) {
        match self.meta.get(key) {
            Some(meta) => (&meta.root, meta.strict),
            None => (fallback, false),
        }
    }

    pub fn local(&self, key: &str) -> bool {
        self.meta.get(key).is_none_or(|meta| meta.local)
    }

    pub fn prefix(&self, key: &str) -> String {
        match self.meta.get(key) {
            Some(meta) if meta.qualified => format!("{}${}", meta.ns, meta.module),
            Some(meta) => meta.module.clone(),
            None => key.to_owned(),
        }
    }

    pub fn traitname(&self, owner: &str, name: &str) -> String {
        let count = self.interfaces.keys().filter(|(_, n)| n == name).count();
        match count <= 1 {
            true => name.to_owned(),
            false => format!("{}${name}", self.prefix(owner)),
        }
    }

    pub fn target(&self, stem: &str, alias: &str) -> String {
        self.imports
            .get(&(stem.to_owned(), alias.to_owned()))
            .map_or_else(|| alias.to_owned(), |(leaf, _)| leaf.clone())
    }

    pub fn unalias(&self, stem: &str, name: &str) -> (String, Spec) {
        let mut current = (stem.to_owned(), name.to_owned());
        for _ in 0..8 {
            let Some(alias) = self.aliases.get(&current) else {
                break;
            };
            if !alias.generics.is_empty() {
                break;
            }
            match &alias.target {
                Spec::Named {
                    module: Some(m),
                    name: n,
                    arguments,
                } if arguments.is_empty() => current = (self.target(&current.0, m), n.clone()),
                Spec::Named {
                    module: None,
                    name: n,
                    arguments,
                } if arguments.is_empty() => current = (current.0.clone(), n.clone()),
                other => return (current.0, other.clone()),
            }
        }
        (
            current.0,
            Spec::Named {
                module: None,
                name: current.1,
                arguments: Vec::new(),
            },
        )
    }

    pub fn unique(&self, name: &str) -> bool {
        let s = self.structs.keys().filter(|(_, n)| n == name).count();
        let e = self.enums.keys().filter(|(_, n)| n == name).count();
        s + e <= 1
    }
}
