use super::World;
use simplex::tree::{Conformance, Decorator, Expression, Spec};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct Claim {
    pub module: String,
    pub subject: String,
    pub target: (String, String),
    pub arguments: Vec<Spec>,
    pub methods: BTreeMap<String, Expression>,
    pub derived: bool,
    pub linked: bool,
}

impl World {
    pub(super) fn derives(&mut self, stem: &str, subject: &str, list: &[Decorator], linked: bool) {
        for dec in list {
            if dec.module.is_some() || dec.name != "derive" {
                continue;
            }
            for arg in &dec.arguments {
                self.derived(stem, subject, arg, linked);
            }
        }
    }

    fn derived(&mut self, stem: &str, subject: &str, arg: &Expression, linked: bool) {
        let (owner, name) = match arg {
            Expression::Word { text, .. } => (stem.to_owned(), text.clone()),
            Expression::Member { base, field, .. } => {
                let Expression::Word { text, .. } = base.as_ref() else {
                    return;
                };
                (self.target(stem, text), field.clone())
            }
            _ => return,
        };
        if owner == stem && name == "Copy" {
            if !linked || self.pubdylib(stem, subject) {
                self.copies.insert((stem.to_owned(), subject.to_owned()));
            }
            return;
        }
        self.claims.push(Claim {
            module: stem.to_owned(),
            subject: subject.to_owned(),
            target: (owner, name),
            arguments: Vec::new(),
            methods: BTreeMap::new(),
            derived: true,
            linked,
        });
    }

    pub(super) fn conform(&mut self, stem: &str, conf: &Conformance, linked: bool) {
        let Spec::Named {
            module,
            name,
            arguments,
        } = &conf.contract
        else {
            return;
        };
        let owner = match module {
            Some(alias) => self.target(stem, alias),
            None => stem.to_owned(),
        };
        if module.is_none() && name == "Copy" {
            self.copies.insert((stem.to_owned(), conf.subject.clone()));
            return;
        }
        let methods = conf
            .methods
            .iter()
            .map(|m| (m.name.clone(), m.value.clone()))
            .collect();
        self.claims.push(Claim {
            module: stem.to_owned(),
            subject: conf.subject.clone(),
            target: (owner, name.clone()),
            arguments: arguments.clone(),
            methods,
            derived: false,
            linked,
        });
    }

    pub(super) fn finalize(&mut self) {
        let copies: Vec<(String, String)> = self.copies.iter().cloned().collect();
        for (stem, name) in copies {
            if !self.local(&stem)
                && self.libraries.contains_key(&stem)
                && !self.pubdylib(&stem, &name)
            {
                self.copies.remove(&(stem, name));
            }
        }
        let mut normalized = Vec::with_capacity(self.claims.len());
        let mut seen = BTreeSet::new();
        for mut claim in std::mem::take(&mut self.claims) {
            let (sowner, sspec) = self.unalias(&claim.module, &claim.subject);
            if let Spec::Named { name: sname, .. } = sspec
                && sowner == claim.module
            {
                claim.subject = sname;
            }
            let (real, resolved) = self.unalias(&claim.target.0, &claim.target.1);
            if let Spec::Named {
                module,
                name,
                arguments,
            } = resolved
            {
                let iowner = match module {
                    Some(alias) => self.target(&real, &alias),
                    None => real,
                };
                claim.target = (iowner, name);
                if claim.arguments.is_empty() {
                    claim.arguments = arguments;
                }
            }
            if claim.target.1 == "Copy" {
                if !claim.linked || self.pubdylib(&claim.module, &claim.subject) {
                    self.copies
                        .insert((claim.module.clone(), claim.subject.clone()));
                }
                continue;
            }
            if claim.linked {
                let allowed = self.pubdylib(&claim.module, &claim.subject)
                    && self.pubiface(&claim.target)
                    && self.libraries.contains_key(&claim.module);
                if !allowed {
                    continue;
                }
            }
            let key = format!(
                "{}|{}|{}|{}|{:?}",
                claim.module, claim.subject, claim.target.0, claim.target.1, claim.arguments
            );
            if seen.insert(key) {
                normalized.push(claim);
            }
        }
        self.claims = normalized;
    }

    pub fn pubdylib(&self, stem: &str, name: &str) -> bool {
        let pair = (stem.to_owned(), name.to_owned());
        self.structs
            .get(&pair)
            .is_some_and(|s| s.public && s.dynamic && s.generics.is_empty())
            || self
                .enums
                .get(&pair)
                .is_some_and(|e| e.public && e.dynamic && e.generics.is_empty())
    }

    pub fn pubiface(&self, target: &(String, String)) -> bool {
        self.interfaces.get(target).is_none_or(|i| i.public)
    }

    pub fn subject(&self, claim: &Claim) -> (String, String) {
        let (owner, spec) = self.unalias(&claim.module, &claim.subject);
        match spec {
            Spec::Named { name, .. } => (owner, name),
            _ => (claim.module.clone(), claim.subject.clone()),
        }
    }
}
