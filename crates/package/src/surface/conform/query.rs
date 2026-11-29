use super::qualify;
use crate::surface::loader::Unit;
use crate::surface::resolve::{Catalog, Subst};
use crate::surface::types::{Kind, primitive};
use simplex::tree::{Contract, Spec};

type Bound<'a> = (String, &'a Contract, Vec<Kind>);

impl<'a> Catalog<'a> {
    pub(super) fn subject(&self, owner: &str, name: &str) -> Option<(String, String, bool)> {
        let (real, resolved) = self.unalias(owner, name)?;
        let key = (real.clone(), resolved.clone());
        if let Some(def) = self.structs.get(&key) {
            return def
                .public
                .then_some((real, resolved, def.dynamic && def.generics.is_empty()));
        }
        let def = self.enums.get(&key)?;
        def.public
            .then_some((real, resolved, def.dynamic && def.generics.is_empty()))
    }

    pub(super) fn exposed(
        &mut self,
        unit: &Unit,
        spec: &Spec,
    ) -> Option<(Option<Bound<'a>>, bool)> {
        let Spec::Named {
            module,
            name,
            arguments,
        } = spec
        else {
            return None;
        };
        if let Some(alias) = module
            && unit.external.contains_key(alias)
        {
            return Some((None, true));
        }
        let owner = match module {
            Some(alias) => unit.locals.get(alias)?.clone(),
            None => unit.id.clone(),
        };
        let args: Vec<Kind> = arguments
            .iter()
            .map(|item| self.resolve(&unit.id, item, &Subst::new(), 0))
            .collect();
        let (real, resolved) = self.unalias(&owner, name)?;
        if real == owner && module.is_none() && resolved == "Copy" {
            return None;
        }
        let def = self.interfaces.get(&(real.clone(), resolved))?;
        def.public.then_some((Some((real, *def, args)), false))
    }

    pub(super) fn visible(&self, unit: &Unit, spec: &Spec) -> bool {
        match spec {
            Spec::Named {
                module,
                name,
                arguments,
            } => {
                let ok = match module {
                    Some(alias) if unit.external.contains_key(alias) => true,
                    Some(alias) => unit
                        .locals
                        .get(alias)
                        .is_some_and(|target| self.exported(target, name)),
                    None => primitive(name).is_some() || self.exported(&unit.id, name),
                };
                ok && arguments.iter().all(|arg| self.visible(unit, arg))
            }
            Spec::Borrow { target, .. } | Spec::Slice(target) => self.visible(unit, target),
            Spec::Callable { inputs, output, .. } => {
                inputs.iter().all(|item| self.visible(unit, item))
                    && output.as_deref().is_none_or(|out| self.visible(unit, out))
            }
        }
    }

    fn exported(&self, owner: &str, name: &str) -> bool {
        if matches!(name, "Slice" | "List" | "Fiber" | "Origin") {
            return true;
        }
        let key = (owner.to_owned(), name.to_owned());
        if self.structs.get(&key).is_some_and(|d| d.public)
            || self.enums.get(&key).is_some_and(|d| d.public)
        {
            return true;
        }
        self.interfaces.get(&key).is_some_and(|d| d.public)
            || self.aliases.get(&key).is_some_and(|d| d.public)
    }

    fn unalias(&self, owner: &str, name: &str) -> Option<(String, String)> {
        let mut current = (owner.to_owned(), name.to_owned());
        for _ in 0..8 {
            let Some(alias) = self.aliases.get(&current) else {
                return Some(current);
            };
            if !alias.generics.is_empty() {
                return None;
            }
            match &alias.target {
                Spec::Named {
                    module: None,
                    name: next,
                    arguments,
                } if arguments.is_empty() => current.1.clone_from(next),
                Spec::Named {
                    module: Some(prefix),
                    name: next,
                    arguments,
                } if arguments.is_empty() => {
                    let target = self.units.get(&current.0)?.locals.get(prefix)?;
                    current = (target.clone(), next.clone());
                }
                _ => return None,
            }
        }
        Some(current)
    }

    pub(super) fn nominal(&self, owner: &str, name: &str) -> Kind {
        let qualified = qualify(owner, name);
        if self
            .enums
            .contains_key(&(owner.to_owned(), name.to_owned()))
        {
            Kind::Choice(qualified, Vec::new())
        } else {
            Kind::Record(qualified, Vec::new())
        }
    }
}
