use crate::front::types::{Map, Typing};
use crate::layout::Type;
use simplex::tree as syntax;

pub fn unbound(spec: &syntax::Spec, generics: &[syntax::Generic], subst: &Map) -> bool {
    match spec {
        syntax::Spec::Named {
            module,
            name,
            arguments,
        } => {
            let free = module.is_none() && !subst.contains_key(name);
            let hit = free && generics.iter().any(|g| g.name == *name);
            hit || arguments.iter().any(|a| unbound(a, generics, subst))
        }
        syntax::Spec::Borrow { target, .. } | syntax::Spec::Slice(target) => {
            unbound(target, generics, subst)
        }
        _ => false,
    }
}

pub fn unify(
    ctx: (&Typing<'_>, &syntax::Spec),
    actual: &Type,
    generics: &[syntax::Generic],
    subst: &mut Map,
) {
    let (typing, spec) = ctx;
    match (spec, actual) {
        (
            syntax::Spec::Named {
                module: None,
                name,
                arguments,
            },
            _,
        ) if arguments.is_empty() && generics.iter().any(|g| g.name == *name) => {
            subst.entry(name.clone()).or_insert_with(|| actual.clone());
        }
        (syntax::Spec::Named { arguments, .. }, Type::Record(key) | Type::Choice(key))
            if !arguments.is_empty() =>
        {
            unifyrecord((typing, arguments), key, generics, subst)
        }
        (
            syntax::Spec::Named { arguments, .. },
            Type::List(inner) | Type::Fiber(inner) | Type::Slice(inner),
        ) if arguments.len() == 1 => unify((typing, &arguments[0]), inner, generics, subst),
        (syntax::Spec::Borrow { target, .. }, Type::Pointer(inner)) => {
            unify((typing, target), inner, generics, subst);
        }
        (syntax::Spec::Slice(elem), Type::Slice(inner)) => {
            unify((typing, elem), inner, generics, subst);
        }
        _ => {}
    }
}

fn unifyrecord(
    ctx: (&Typing<'_>, &[syntax::Spec]),
    key: &str,
    generics: &[syntax::Generic],
    subst: &mut Map,
) {
    let (typing, arguments) = ctx;
    let Some((_, _, args)) = typing.owner(key) else {
        return;
    };
    for (sub, found) in arguments.iter().zip(args) {
        unify((typing, sub), found, generics, subst);
    }
}
