use super::World;
use simplex::tree::Spec;
use std::collections::BTreeMap;

pub type Shapes = BTreeMap<String, Shape>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Unknown,
    Void,
    Scalar(String),
    Nominal(String, String, Vec<Shape>),
    Borrow(bool, Box<Shape>),
    Slice(Box<Shape>),
    List(Box<Shape>),
    Fiber(Box<Shape>),
    Callable(bool, Vec<Shape>, Box<Shape>),
}

impl Shape {
    pub fn matches(&self, actual: &Self) -> bool {
        match (self, actual) {
            (Self::Unknown, _) | (_, Self::Unknown) => true,
            (a, b) if a == b => true,
            (Self::Borrow(em, ei), Self::Borrow(am, ai)) => (!*em || *am) && ei.matches(ai),
            (Self::Slice(ei), Self::Slice(ai))
            | (Self::List(ei), Self::List(ai))
            | (Self::Fiber(ei), Self::Fiber(ai)) => ei.matches(ai),
            (Self::Nominal(eo, en, ea), Self::Nominal(ao, an, aa)) => {
                eo == ao && en == an && same(ea, aa)
            }
            (Self::Callable(ea, ei, eo), Self::Callable(aa, ai, ao)) => {
                ea == aa && same(ei, ai) && eo.matches(ao)
            }
            _ => false,
        }
    }

    pub fn mangle(&self, local: &str) -> String {
        match self {
            Self::Unknown | Self::Void => String::from("void"),
            Self::Scalar(name) => name.clone(),
            Self::Borrow(true, inner) => format!("mut${}", inner.mangle(local)),
            Self::Borrow(false, inner) => format!("ptr${}", inner.mangle(local)),
            Self::Slice(inner) => format!("slice${}", inner.mangle(local)),
            Self::List(inner) => format!("list${}", inner.mangle(local)),
            Self::Fiber(inner) => format!("fiber${}", inner.mangle(local)),
            Self::Nominal(owner, name, args) => nominal(owner, name, args, local),
            Self::Callable(_, ins, out) => {
                let parts: Vec<String> = ins.iter().map(|i| i.mangle(local)).collect();
                format!("fn${}${}", parts.join("$"), out.mangle(local))
            }
        }
    }
}

fn nominal(owner: &str, name: &str, args: &[Shape], local: &str) -> String {
    let head = match owner == local || owner.is_empty() {
        true => name.to_owned(),
        false => format!("{owner}${name}"),
    };
    if args.is_empty() {
        return head;
    }
    let parts: Vec<String> = args.iter().map(|a| a.mangle(local)).collect();
    format!("{head}${}", parts.join("$"))
}

fn same(left: &[Shape], right: &[Shape]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a.matches(b))
}

impl World {
    pub fn shape(&self, stem: &str, spec: &Spec, subst: &Shapes) -> Shape {
        self.shaped(stem, spec, subst, 0)
    }

    fn shaped(&self, stem: &str, spec: &Spec, subst: &Shapes, depth: usize) -> Shape {
        if depth > 16 {
            return Shape::Unknown;
        }
        match spec {
            Spec::Slice(inner) => {
                Shape::Slice(Box::new(self.shaped(stem, inner, subst, depth + 1)))
            }
            Spec::Borrow { mutable, target } => Shape::Borrow(
                *mutable,
                Box::new(self.shaped(stem, target, subst, depth + 1)),
            ),
            Spec::Callable {
                asynchronous,
                inputs,
                output,
            } => {
                let ins = inputs
                    .iter()
                    .map(|i| self.shaped(stem, i, subst, depth + 1))
                    .collect();
                let out = output
                    .as_deref()
                    .map_or(Shape::Void, |o| self.shaped(stem, o, subst, depth + 1));
                Shape::Callable(*asynchronous, ins, Box::new(out))
            }
            Spec::Named {
                module,
                name,
                arguments,
            } => self.namedshape(
                (stem, module.as_deref()),
                (name, arguments),
                subst,
                depth + 1,
            ),
        }
    }

    fn namedshape(
        &self,
        scope: (&str, Option<&str>),
        pair: (&str, &[Spec]),
        subst: &Shapes,
        depth: usize,
    ) -> Shape {
        let (stem, module) = scope;
        let (name, arguments) = pair;
        if module.is_none()
            && let Some(hit) = self.intrinsic(stem, name, arguments, (subst, depth))
        {
            return hit;
        }
        let owner = module.map_or_else(|| stem.to_owned(), |m| self.target(stem, m));
        let args: Vec<Shape> = arguments
            .iter()
            .map(|a| self.shaped(stem, a, subst, depth))
            .collect();
        let key = (owner.clone(), name.to_owned());
        if let Some(alias) = self.aliases.get(&key) {
            let next: Shapes = alias
                .generics
                .iter()
                .zip(&args)
                .map(|(g, s)| (g.name.clone(), s.clone()))
                .collect();
            return self.shaped(&owner, &alias.target, &next, depth);
        }
        let known = self.structs.contains_key(&key)
            || self.enums.contains_key(&key)
            || self.interfaces.contains_key(&key);
        if !known && module.is_none() && arguments.is_empty() {
            return Shape::Unknown;
        }
        let (ns, modname) = self.coords("", &owner);
        let canon = match ns.is_empty() {
            true => modname.to_owned(),
            false => format!("{ns}${modname}"),
        };
        Shape::Nominal(canon, name.to_owned(), args)
    }

    fn intrinsic(
        &self,
        stem: &str,
        name: &str,
        arguments: &[Spec],
        ctx: (&Shapes, usize),
    ) -> Option<Shape> {
        let (subst, depth) = ctx;
        if arguments.is_empty()
            && let Some(bound) = subst.get(name)
        {
            return Some(bound.clone());
        }
        if scalar(name) {
            return Some(Shape::Scalar(name.to_owned()));
        }
        let [single] = arguments else {
            return None;
        };
        match name {
            "Slice" => Some(Shape::Slice(Box::new(
                self.shaped(stem, single, subst, depth),
            ))),
            "List" => Some(Shape::List(Box::new(
                self.shaped(stem, single, subst, depth),
            ))),
            "Fiber" => Some(Shape::Fiber(Box::new(
                self.shaped(stem, single, subst, depth),
            ))),
            _ => None,
        }
    }
}

fn scalar(name: &str) -> bool {
    matches!(
        name,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "isize"
            | "f32"
            | "f64"
            | "bool"
            | "Text"
            | "Bytes"
            | "str"
            | "Origin"
    )
}
