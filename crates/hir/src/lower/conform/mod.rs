mod forward;

use crate::eval::derive::synthesize;
use crate::front::numeric::encode;
use crate::front::types::Map;
use crate::front::world::Claim;
use crate::layout::{Mangle, Type};
use crate::lower::engine::{Engine, Spec};
use crate::tree::Table;
use std::collections::BTreeMap;

pub(super) struct Slot {
    pub(super) name: String,
    pub(super) inputs: Vec<(String, Type)>,
    pub(super) output: Type,
    pub(super) asynchronous: bool,
}

impl<'a> Engine<'a> {
    pub fn conformances(&mut self) {
        let claims = self.world.claims.clone();
        for claim in &claims {
            if claim.linked {
                continue;
            }
            let pair = self.world.subject(claim);
            let structs = &self.world.structs;
            let enums = &self.world.enums;
            let generic = structs.get(&pair).is_some_and(|s| !s.generics.is_empty())
                || enums.get(&pair).is_some_and(|e| !e.generics.is_empty());
            if !generic {
                self.table(claim, &[]);
            }
        }
    }

    pub fn table(&mut self, claim: &Claim, args: &[Type]) -> String {
        let (sowner, sraw) = self.world.subject(claim);
        let subject = self.typing.nominal(&sowner, &sraw, args);
        if claim.linked {
            return self.forward(claim, &subject);
        }
        let label = mangled(&claim.subject, args);
        let contract = self.suffix(claim);
        let sym = self.vtable(&claim.module, &label, &contract);
        if self.tables.contains_key(&sym) {
            return sym;
        }
        let subst = self.substitution(claim, &subject, args);
        let order = self.slots(claim, &subject);
        let mut methods = Vec::new();
        for slot in order {
            let msym = Mangle::method(&sym, &slot.name);
            methods.push(msym.clone());
            self.implement(
                claim,
                &subject,
                (&msym, &slot.name),
                (&subst, slot.inputs, slot.output),
            );
        }
        if claim.target.1 != "Copy" {
            self.tables.insert(
                sym.clone(),
                Table {
                    symbol: sym.clone(),
                    subject: label,
                    contract,
                    methods,
                },
            );
        }
        sym
    }

    pub(super) fn suffix(&mut self, claim: &Claim) -> String {
        let (cns, cmod) = self.coords(&claim.module);
        let (ins, imod) = self.coords(&claim.target.0);
        let head = match (ins, imod) == (cns, cmod) {
            true => claim.target.1.clone(),
            false => format!("{ins}${imod}${}", claim.target.1),
        };
        if claim.arguments.is_empty() {
            return head;
        }
        let local = format!("{cns}${cmod}");
        let empty = crate::front::world::Shapes::new();
        let parts: Vec<String> = claim
            .arguments
            .iter()
            .map(|a| self.world.shape(&claim.module, a, &empty).mangle(&local))
            .collect();
        format!("{head}${}", parts.join("$"))
    }

    fn exposed(&self, claim: &Claim) -> bool {
        let local = self.shared && self.world.local(&claim.module);
        let (sowner, sraw) = self.world.subject(claim);
        local && self.world.pubdylib(&sowner, &sraw) && self.world.pubiface(&claim.target)
    }

    fn substitution(&self, claim: &Claim, subject: &Type, args: &[Type]) -> Map {
        let mut subst = Map::new();
        subst.insert(String::from("Self"), subject.clone());
        let pair = self.world.subject(claim);
        let gens = self
            .world
            .structs
            .get(&pair)
            .map(|d| &d.generics)
            .or_else(|| self.world.enums.get(&pair).map(|d| &d.generics));
        if let Some(list) = gens {
            for (g, t) in list.iter().zip(args) {
                subst.insert(g.name.clone(), t.clone());
            }
        }
        subst
    }

    fn implement(
        &mut self,
        claim: &Claim,
        subject: &Type,
        names: (&str, &str),
        sig: (&Map, Vec<(String, Type)>, Type),
    ) {
        let (msym, mname) = names;
        if !self.seen.insert(msym.to_owned()) {
            return;
        }
        let exported = self.exposed(claim);
        if claim.derived {
            let mut routine = synthesize(
                (msym.to_owned(), subject),
                (sig.1, sig.2),
                &self.typing.catalog,
            );
            routine.exported = exported;
            self.routines.push(routine);
            return;
        }
        if let Some(expr) = claim.methods.get(mname).cloned() {
            let none = BTreeMap::new();
            let spec = Spec {
                expr: &expr,
                subst: sig.0,
                constants: &none,
                exported,
            };
            let routine = self.callable((&claim.module, msym.to_owned()), &spec);
            self.routines.push(routine);
        }
    }

    pub(super) fn slots(&mut self, claim: &Claim, subject: &Type) -> Vec<Slot> {
        let Some(contract) = self.world.interfaces.get(&claim.target).cloned() else {
            return claim
                .methods
                .keys()
                .map(|k| Slot {
                    name: k.clone(),
                    inputs: Vec::new(),
                    output: Type::Void,
                    asynchronous: false,
                })
                .collect();
        };
        let mut subst = Map::new();
        subst.insert(String::from("Self"), subject.clone());
        let empty = Map::new();
        for (g, spec) in contract.generics.iter().zip(&claim.arguments) {
            let resolved = self.typing.resolve(&claim.module, spec, &empty);
            subst.insert(g.name.clone(), resolved);
        }
        contract
            .methods
            .iter()
            .map(|r| {
                let inputs = r
                    .inputs
                    .iter()
                    .map(|p| {
                        (
                            p.name.clone(),
                            self.typing
                                .optional(&claim.target.0, p.annotation.as_ref(), &subst),
                        )
                    })
                    .collect();
                let output = self
                    .typing
                    .optional(&claim.target.0, r.output.as_ref(), &subst);
                Slot {
                    name: r.name.clone(),
                    inputs,
                    output,
                    asynchronous: r.asynchronous,
                }
            })
            .collect()
    }
}

fn mangled(subject: &str, args: &[Type]) -> String {
    match args.is_empty() {
        true => subject.to_owned(),
        false => {
            let parts: Vec<String> = args.iter().map(encode).collect();
            format!("{subject}${}", parts.join("$"))
        }
    }
}
