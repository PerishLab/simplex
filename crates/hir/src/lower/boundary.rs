use crate::front::types::Map;
use crate::layout::Type;
use crate::lower::engine::{Engine, Spec};
use crate::tree::Import;
use simplex::tree as syntax;
use std::collections::BTreeMap;

impl<'a> Engine<'a> {
    pub fn boundaries(&mut self) {
        for ((stem, local), ext) in &self.world.externals {
            let abi = crate::eval::asset::trim(&ext.abi);
            let sym = crate::eval::asset::trim(&ext.symbol);
            let lib = (abi == "c").then(|| String::from("libc.so.6"));
            if let Some(name) = &lib {
                self.libraries.insert(name.clone());
            }
            let inputs = ext
                .inputs
                .iter()
                .map(|p| {
                    self.typing
                        .optional(stem, p.annotation.as_ref(), &Map::new())
                })
                .collect();
            let output = self.typing.optional(stem, ext.output.as_ref(), &Map::new());
            self.imports.insert(
                sym.clone(),
                Import {
                    local: local.clone(),
                    symbol: sym,
                    library: lib,
                    inputs,
                    output,
                },
            );
        }
        let dynamics = self.world.dynamics.clone();
        for (leaf, lib) in &dynamics {
            self.libraries.insert(lib.clone());
            self.external(leaf, lib);
        }
    }

    fn external(&mut self, leaf: &str, lib: &str) {
        for ((stem, name), s) in &self.world.structs {
            if stem == leaf && s.dynamic && s.generics.is_empty() {
                self.typing.nominal(stem, name, &[]);
            }
        }
        for ((stem, name), e) in &self.world.enums {
            if stem == leaf && e.dynamic && e.generics.is_empty() {
                self.typing.nominal(stem, name, &[]);
            }
        }
        for ((stem, name), b) in &self.world.bindings {
            if stem != leaf || !b.dynamic {
                continue;
            }
            let syntax::Expression::Function {
                asynchronous,
                inputs,
                output,
                ..
            } = &b.value
            else {
                continue;
            };
            let params = inputs
                .iter()
                .map(|p| {
                    self.typing
                        .optional(stem, p.annotation.as_ref(), &Map::new())
                })
                .collect();
            let raw = match output {
                Some(spec) => self.typing.resolve(stem, spec, &Map::new()),
                None => {
                    let (empty, none) = (Map::new(), BTreeMap::new());
                    let probe = Spec {
                        expr: &b.value,
                        subst: &empty,
                        constants: &none,
                        exported: false,
                    };
                    let saved = self.routines.len();
                    let built = self.callable((stem, String::new()), &probe);
                    self.routines.truncate(saved);
                    built.output
                }
            };
            let out = match asynchronous {
                true => Type::Fiber(Box::new(raw)),
                false => raw,
            };
            let symbol = self.symbol(leaf, name);
            let module = self.coords(leaf).1.to_owned();
            self.imports.insert(
                symbol.clone(),
                Import {
                    local: format!("{module}.{name}"),
                    symbol,
                    library: Some(lib.to_owned()),
                    inputs: params,
                    output: out,
                },
            );
        }
    }
}
