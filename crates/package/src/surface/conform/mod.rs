mod query;

use super::loader::{Graph, Unit};
use super::resolve::{Catalog, Subst, bind};
use super::syntax::prefix;
use super::types::{Kind, primitive};
use simplex::tree::{Contract, Decorator, Entry, Expression, Spec, Statement};
use std::collections::BTreeMap;

type Maps<'b> = (
    &'b mut BTreeMap<String, String>,
    &'b mut BTreeMap<String, String>,
);

pub(crate) fn collect(
    graph: &Graph,
    exports: &mut BTreeMap<String, String>,
    layouts: &mut BTreeMap<String, String>,
) {
    let mut catalog = Catalog::new(graph);
    for unit in &graph.units {
        catalog.conformances(unit, exports, layouts);
    }
}

impl<'a> Catalog<'a> {
    fn conformances(
        &mut self,
        unit: &Unit,
        exports: &mut BTreeMap<String, String>,
        layouts: &mut BTreeMap<String, String>,
    ) {
        let head = prefix(&unit.id);
        for item in &unit.program.items {
            match &item.statement {
                Statement::Struct(def) => {
                    self.derives(
                        unit,
                        (&head, &def.name),
                        &def.decorators,
                        (exports, layouts),
                    );
                }
                Statement::Enum(def) => {
                    self.derives(
                        unit,
                        (&head, &def.name),
                        &def.decorators,
                        (exports, layouts),
                    );
                }
                Statement::Conform(conf) => {
                    self.claim(
                        unit,
                        (&head, &conf.subject),
                        (&conf.contract, Some(&conf.methods)),
                        (exports, layouts),
                    );
                }
                _ => {}
            }
        }
    }

    fn derives(&mut self, unit: &Unit, subject: (&str, &str), list: &[Decorator], out: Maps<'_>) {
        let (exports, layouts) = out;
        for dec in list {
            if dec.module.is_some() || dec.name != "derive" {
                continue;
            }
            for arg in &dec.arguments {
                if let Some(spec) = target(arg) {
                    self.claim(unit, subject, (&spec, None), (exports, layouts));
                }
            }
        }
    }

    fn claim(
        &mut self,
        unit: &Unit,
        subject: (&str, &str),
        pair: (&Spec, Option<&[Entry]>),
        out: Maps<'_>,
    ) {
        let (head, raw) = subject;
        let (contract, entries) = pair;
        let Some((sowner, sname, dynamic)) = self.subject(&unit.id, raw) else {
            return;
        };
        let Some((iface, external)) = self.exposed(unit, contract) else {
            return;
        };
        if !self.visible(unit, contract) {
            return;
        }
        let cspec = unit.spec(contract);
        let sref = qualify(&sowner, &sname);
        let mut api = format!("conform;dylib={dynamic};subject={sref};contract={cspec}");
        if external && let Some(list) = entries {
            api.push_str(&format!(";methods=[{}]", signatures(unit, list)));
        }
        out.0.insert(format!("{head}conform:{raw}:{cspec}"), api);
        if !dynamic {
            return;
        }
        let skind = self.nominal(&sowner, &sname);
        let ckind = self.resolve(&unit.id, contract, &Subst::new(), 0);
        let slots = match iface {
            Some((iowner, def, args)) => self.vtable(&iowner, def, &args, &skind),
            None => self.manual(unit, entries.unwrap_or(&[]), &skind),
        };
        out.1.insert(
            format!("{head}conform:{raw}:{}", ckind.label()),
            format!(
                "conform;dylib=true;subject={};contract={};slots=[{slots}]",
                skind.label(),
                ckind.label()
            ),
        );
    }

    fn vtable(&mut self, owner: &str, def: &Contract, args: &[Kind], subject: &Kind) -> String {
        let mut subst = bind(&def.generics, args);
        subst.insert(String::from("Self"), subject.clone());
        let slots: Vec<String> = def
            .methods
            .iter()
            .enumerate()
            .map(|(slot, req)| {
                let inputs = self.parameters(owner, &req.inputs, &subst);
                let raw = req
                    .output
                    .as_ref()
                    .map_or(Kind::Void, |spec| self.resolve(owner, spec, &subst, 0));
                let ret = match req.asynchronous {
                    true => Kind::Fiber(Box::new(raw)),
                    false => raw,
                };
                let fp = self.footprint(&ret);
                format!(
                    "{slot}:{}:async={}({inputs})->{}({})",
                    req.name,
                    req.asynchronous,
                    ret.label(),
                    fp.render()
                )
            })
            .collect();
        slots.join(";")
    }

    fn manual(&mut self, unit: &Unit, entries: &[Entry], subject: &Kind) -> String {
        let mut subst = Subst::new();
        subst.insert(String::from("Self"), subject.clone());
        let mut slots = Vec::new();
        for (slot, entry) in entries.iter().enumerate() {
            let Expression::Function {
                asynchronous,
                inputs,
                output,
                body,
                ..
            } = &entry.value
            else {
                continue;
            };
            let params = self.parameters(&unit.id, inputs, &subst);
            let raw = match output {
                Some(spec) => self.resolve(&unit.id, spec, &subst, 0),
                None => primitive(&unit.inferred(body)).unwrap_or(Kind::Void),
            };
            let ret = match asynchronous {
                true => Kind::Fiber(Box::new(raw)),
                false => raw,
            };
            let fp = self.footprint(&ret);
            slots.push(format!(
                "{slot}:{}:async={asynchronous}({params})->{}({})",
                entry.name,
                ret.label(),
                fp.render()
            ));
        }
        slots.join(";")
    }
}

fn target(arg: &Expression) -> Option<Spec> {
    match arg {
        Expression::Word { text, .. } => Some(Spec::Named {
            module: None,
            name: text.clone(),
            arguments: Vec::new(),
        }),
        Expression::Member { base, field, .. } => {
            let Expression::Word { text, .. } = base.as_ref() else {
                return None;
            };
            Some(Spec::Named {
                module: Some(text.clone()),
                name: field.clone(),
                arguments: Vec::new(),
            })
        }
        _ => None,
    }
}

fn signatures(unit: &Unit, entries: &[Entry]) -> String {
    let mut parts = Vec::new();
    for entry in entries {
        if let Expression::Function {
            asynchronous,
            inputs,
            output,
            body,
            ..
        } = &entry.value
        {
            let ret = output
                .as_ref()
                .map_or_else(|| unit.inferred(body), |spec| unit.spec(spec));
            parts.push(format!(
                "{}:async={asynchronous}({})->{ret}",
                entry.name,
                unit.parameters(inputs)
            ));
        }
    }
    parts.join(";")
}

pub(super) fn qualify(owner: &str, name: &str) -> String {
    match owner.is_empty() {
        true => name.to_owned(),
        false => format!("{owner}.{name}"),
    }
}
