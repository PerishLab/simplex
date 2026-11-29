use crate::front::world::Claim;
use crate::layout::{Mangle, Type};
use crate::lower::engine::Engine;
use crate::tree::{Expression, Import, Routine, Statement, Table};

impl<'a> Engine<'a> {
    pub(super) fn forward(&mut self, claim: &Claim, subject: &Type) -> String {
        let (dns, dmod) = self.coords(&claim.module);
        let (dns, dmod) = (dns.to_owned(), dmod.to_owned());
        let contract = self.suffix(claim);
        let sym = format!(
            "sx$vt$fwd${}${dns}${dmod}${}${contract}",
            self.ns, claim.subject
        );
        if self.tables.contains_key(&sym) {
            return sym;
        }
        let order = self.slots(claim, subject);
        let mut methods = Vec::with_capacity(order.len());
        for slot in order {
            let (ext, ret) = self.imported(
                claim,
                &slot.name,
                (&slot.inputs, &slot.output, slot.asynchronous),
            );
            let thunk = Mangle::method(&sym, &slot.name);
            if self.seen.insert(thunk.clone()) {
                self.routines
                    .push(wrapper(thunk.clone(), slot.inputs, ext, ret));
            }
            methods.push(thunk);
        }
        self.tables.insert(
            sym.clone(),
            Table {
                symbol: sym.clone(),
                subject: claim.subject.clone(),
                contract,
                methods,
            },
        );
        sym
    }

    pub fn importmethod(
        &mut self,
        claim: &Claim,
        args: &[Type],
        field: &str,
    ) -> (String, Vec<(String, Type)>, Type) {
        let (sowner, sraw) = self.world.subject(claim);
        let subject = self.typing.nominal(&sowner, &sraw, args);
        let order = self.slots(claim, &subject);
        let Some(slot) = order.into_iter().find(|s| s.name == field) else {
            let sym = self.symbol(&claim.module, field);
            return (sym, Vec::new(), Type::Void);
        };
        let (ext, ret) = self.imported(
            claim,
            field,
            (&slot.inputs, &slot.output, slot.asynchronous),
        );
        (ext, slot.inputs, ret)
    }

    fn imported(
        &mut self,
        claim: &Claim,
        mname: &str,
        sig: (&[(String, Type)], &Type, bool),
    ) -> (String, Type) {
        let contract = self.suffix(claim);
        let vsym = self.vtable(&claim.module, &claim.subject, &contract);
        let msym = Mangle::method(&vsym, mname);
        let ret = match sig.2 {
            true => Type::Fiber(Box::new(sig.1.clone())),
            false => sig.1.clone(),
        };
        let lib = self.world.libraries.get(&claim.module).cloned();
        if let Some(name) = &lib {
            self.libraries.insert(name.clone());
        }
        self.imports.entry(msym.clone()).or_insert_with(|| Import {
            local: msym.clone(),
            symbol: msym.clone(),
            library: lib,
            inputs: sig.0.iter().map(|(_, t)| t.clone()).collect(),
            output: ret.clone(),
        });
        (msym, ret)
    }
}

fn wrapper(symbol: String, inputs: Vec<(String, Type)>, ext: String, output: Type) -> Routine {
    let args = inputs
        .iter()
        .map(|(n, t)| Expression::Local(n.clone(), t.clone()))
        .collect();
    let call = Expression::Call {
        symbol: ext,
        arguments: args,
        kind: output.clone(),
    };
    let body = match output {
        Type::Void => vec![Statement::Evaluate(call)],
        _ => vec![Statement::Result(call)],
    };
    Routine {
        symbol,
        exported: false,
        asynchronous: false,
        inputs,
        output,
        body,
    }
}
