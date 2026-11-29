pub use crate::front::choice::{field, pad};
use crate::front::numeric::{encode, primitive};
use crate::front::world::{Shape, Shapes, World};
use crate::layout::{Catalog, Footprint, Layout, Type};
use simplex::tree::{Generic, Spec};
use std::collections::BTreeMap;

pub type Map = BTreeMap<String, Type>;

#[derive(Clone, Debug)]
pub struct Facet {
    pub owner: String,
    pub name: String,
    pub arguments: Vec<Type>,
    pub shapes: Vec<Shape>,
    pub mutable: bool,
}

pub struct Typing<'a> {
    pub world: &'a World,
    pub catalog: Catalog,
    pub owners: BTreeMap<String, (String, String, Vec<Type>)>,
    pub traits: BTreeMap<String, Facet>,
}

impl<'a> Typing<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            catalog: Catalog::default(),
            owners: BTreeMap::new(),
            traits: BTreeMap::new(),
        }
    }

    pub fn owner(&self, key: &str) -> Option<&(String, String, Vec<Type>)> {
        self.owners.get(key)
    }

    pub fn optional(&mut self, stem: &str, spec: Option<&Spec>, subst: &Map) -> Type {
        spec.map_or(Type::Void, |inner| self.resolve(stem, inner, subst))
    }

    pub fn resolve(&mut self, stem: &str, spec: &Spec, subst: &Map) -> Type {
        match spec {
            Spec::Slice(inner) => Type::Slice(Box::new(self.resolve(stem, inner, subst))),
            Spec::Borrow { mutable, target } => {
                self.borrowed((stem, *mutable), target, (subst, None))
            }
            Spec::Callable {
                asynchronous,
                inputs,
                output,
            } => {
                let params = inputs
                    .iter()
                    .map(|i| self.resolve(stem, i, subst))
                    .collect();
                let raw = self.optional(stem, output.as_deref(), subst);
                let out = match asynchronous {
                    true => Type::Fiber(Box::new(raw)),
                    false => raw,
                };
                Type::Function {
                    inputs: params,
                    output: Box::new(out),
                }
            }
            Spec::Named {
                module,
                name,
                arguments,
            } => self.named(stem, module.as_deref(), (name, arguments), subst),
        }
    }

    fn borrowed(
        &mut self,
        ctx: (&str, bool),
        target: &Spec,
        maps: (&Map, Option<Vec<Shape>>),
    ) -> Type {
        let (stem, mutable) = ctx;
        let (subst, hint) = maps;
        match target {
            Spec::Slice(elem) => Type::Slice(Box::new(self.resolve(stem, elem, subst))),
            Spec::Named {
                module,
                name,
                arguments,
            } => {
                if module.is_none()
                    && arguments.is_empty()
                    && let Some(bound) = subst.get(name)
                {
                    return Type::Pointer(Box::new(bound.clone()));
                }
                let shapes =
                    hint.unwrap_or_else(|| match self.world.shape(stem, target, &Shapes::new()) {
                        Shape::Nominal(_, _, list) => list,
                        _ => Vec::new(),
                    });
                let owner = module
                    .as_deref()
                    .map_or_else(|| stem.to_owned(), |m| self.world.target(stem, m));
                if let Some(alias) = self
                    .world
                    .aliases
                    .get(&(owner.clone(), name.clone()))
                    .cloned()
                {
                    let next = bind(&alias.generics, arguments, (stem, subst), self);
                    return self.borrowed((&owner, mutable), &alias.target, (&next, Some(shapes)));
                }
                if self
                    .world
                    .interfaces
                    .contains_key(&(owner.clone(), name.clone()))
                {
                    let args = arguments
                        .iter()
                        .map(|a| self.resolve(stem, a, subst))
                        .collect();
                    return self.facet((&owner, name), (args, shapes), mutable);
                }
                Type::Pointer(Box::new(self.resolve(stem, target, subst)))
            }
            other => Type::Pointer(Box::new(self.resolve(stem, other, subst))),
        }
    }

    pub fn facet(
        &mut self,
        target: (&str, &str),
        args: (Vec<Type>, Vec<Shape>),
        mutable: bool,
    ) -> Type {
        let (owner, name) = target;
        let (arguments, shapes) = args;
        let head = self.world.traitname(owner, name);
        let core = match arguments.is_empty() {
            true => head,
            false => {
                let parts: Vec<String> = arguments
                    .iter()
                    .enumerate()
                    .map(|(i, t)| match shapes.get(i) {
                        Some(s) if !matches!(s, Shape::Unknown) => s.mangle(""),
                        _ => encode(t),
                    })
                    .collect();
                format!("{head}${}", parts.join("$"))
            }
        };
        let key = match mutable {
            true => format!("var${core}"),
            false => core,
        };
        self.traits.insert(
            key.clone(),
            Facet {
                owner: owner.to_owned(),
                name: name.to_owned(),
                arguments,
                shapes,
                mutable,
            },
        );
        Type::Trait(key)
    }

    fn named(
        &mut self,
        stem: &str,
        module: Option<&str>,
        pair: (&str, &[Spec]),
        subst: &Map,
    ) -> Type {
        let (name, arguments) = pair;
        if module.is_none() {
            if let Some(found) = subst.get(name) {
                return found.clone();
            }
            if let Some(prim) = primitive(name) {
                return prim;
            }
            if let Some(builtin) = self.container(stem, name, arguments, subst) {
                return builtin;
            }
            if name == "Origin" {
                return self.origin();
            }
        }
        let owner = module.map_or_else(|| stem.to_owned(), |m| self.world.target(stem, m));
        let aliases = &self.world.aliases;
        if let Some(alias) = aliases.get(&(owner.clone(), name.to_owned())).cloned() {
            let next = bind(&alias.generics, arguments, (stem, subst), self);
            return self.resolve(&owner, &alias.target, &next);
        }
        let args: Vec<Type> = arguments
            .iter()
            .map(|a| self.resolve(stem, a, subst))
            .collect();
        self.nominal(&owner, name, &args)
    }

    fn container(&mut self, stem: &str, name: &str, args: &[Spec], subst: &Map) -> Option<Type> {
        let [first] = args else {
            return None;
        };
        match name {
            "Slice" => Some(Type::Slice(Box::new(self.resolve(stem, first, subst)))),
            "List" => Some(Type::List(Box::new(self.resolve(stem, first, subst)))),
            "Fiber" => Some(Type::Fiber(Box::new(self.resolve(stem, first, subst)))),
            _ => None,
        }
    }

    pub fn nominal(&mut self, owner: &str, name: &str, args: &[Type]) -> Type {
        let pair = (owner.to_owned(), name.to_owned());
        let structs = &self.world.structs;
        if let Some(def) = structs.get(&pair).cloned() {
            let key = self.label(owner, name, args);
            if !self.catalog.records.contains_key(&key) {
                self.owners.insert(
                    key.clone(),
                    (owner.to_owned(), name.to_owned(), args.to_vec()),
                );
                let layout = self.structure(&key, owner, &def, args);
                self.catalog.records.insert(key.clone(), layout);
            }
            return Type::Record(key);
        }
        if let Some(choice) = self.choice(owner, name, args) {
            return choice;
        }
        if self.world.interfaces.contains_key(&pair) {
            return self.facet((owner, name), (args.to_vec(), Vec::new()), false);
        }
        let key = self.label(owner, name, args);
        self.catalog.records.entry(key.clone()).or_insert(Layout {
            name: key.clone(),
            footprint: Footprint::scalar(8),
            fields: Vec::new(),
        });
        Type::Record(key)
    }

    pub fn label(&self, owner: &str, name: &str, args: &[Type]) -> String {
        let base = match self.world.unique(name) {
            true => name.to_owned(),
            false => format!("{}${name}", self.world.prefix(owner)),
        };
        match args.is_empty() {
            true => base,
            false => {
                let parts: Vec<String> = args.iter().map(encode).collect();
                format!("{base}${}", parts.join("$"))
            }
        }
    }
}

fn bind(generics: &[Generic], args: &[Spec], caller: (&str, &Map), typing: &mut Typing<'_>) -> Map {
    generics
        .iter()
        .zip(args)
        .map(|(g, a)| (g.name.clone(), typing.resolve(caller.0, a, caller.1)))
        .collect()
}
