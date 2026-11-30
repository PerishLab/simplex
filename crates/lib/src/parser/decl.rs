use super::{Stream, capitalized};
use crate::code::{Code, Finding, Token};
use crate::tree::{
    Alias, Conformance, Contract, Entry, Enumeration, Generic, Requirement, Slot, Spec, Statement,
    Structure, Variant,
};

impl<'a> Stream<'a> {
    pub(crate) fn nominal(&mut self, exposure: (bool, bool)) -> Result<Statement, Finding> {
        let kind = self.bump().unwrap();
        let word = self.word()?;
        if !capitalized(&word.text) {
            return Err(word.fault(Code::Model));
        }
        let name = word.text.clone();
        let generics = self.formals()?;
        match kind.text.as_str() {
            "struct" => self.structure(exposure, name, generics),
            "enum" => self.enumeration(exposure, name, generics),
            "interface" => self.contract(exposure, name, generics),
            _ => {
                self.expect("=")?;
                Ok(Statement::Alias(Alias {
                    public: exposure.0,
                    dynamic: exposure.1,
                    name,
                    generics,
                    target: self.spec()?,
                }))
            }
        }
    }

    pub(crate) fn implementation(&mut self) -> Result<Statement, Finding> {
        let name = self.word()?.text.clone();
        let colon = self.expect(":")?;
        let contract = self.spec()?;
        if self.peek().is_some_and(|tok| tok.symbol("=")) {
            return Err(colon.fault(Code::Declaration));
        }
        self.conformance(name, contract)
    }

    fn conformance(&mut self, subject: String, contract: Spec) -> Result<Statement, Finding> {
        let open = self.expect("{")?;
        let mut methods = Vec::new();
        if self.peek().is_some_and(closes) {
            self.bump();
            return Ok(Statement::Conform(Conformance {
                subject,
                contract,
                methods,
            }));
        }
        if self.newlines() == 0 {
            return Err(open.fault(Code::Format));
        }
        while self.peek().is_some_and(|tok| !tok.symbol("}")) {
            let (name, value) = self.named()?;
            self.delimit()?;
            methods.push(Entry { name, value });
        }
        self.expect("}")?;
        Ok(Statement::Conform(Conformance {
            subject,
            contract,
            methods,
        }))
    }

    fn structure(
        &mut self,
        exposure: (bool, bool),
        name: String,
        generics: Vec<Generic>,
    ) -> Result<Statement, Finding> {
        if self.peek().is_some_and(|tok| tok.word("extends")) {
            return Err(self.peek().unwrap().fault(Code::Inheritance));
        }
        let open = self.expect("{")?;
        let mut fields = Vec::new();
        if self.peek().is_some_and(closes) {
            self.bump();
            return Ok(Statement::Struct(Structure {
                decorators: Vec::new(),
                public: exposure.0,
                dynamic: exposure.1,
                name,
                generics,
                fields,
            }));
        }
        if self.newlines() == 0 {
            return Err(open.fault(Code::Format));
        }
        while self.peek().is_some_and(|tok| !tok.symbol("}")) {
            let decorators = self.decorators()?;
            let exposed = if self.peek().is_some_and(|tok| tok.word("pub")) {
                self.bump();
                true
            } else {
                false
            };
            let field = self.word()?.text.clone();
            self.expect(":")?;
            let spec = self.spec()?;
            self.delimit()?;
            fields.push(Slot {
                decorators,
                public: exposed,
                name: field,
                spec,
            });
        }
        self.expect("}")?;
        Ok(Statement::Struct(Structure {
            decorators: Vec::new(),
            public: exposure.0,
            dynamic: exposure.1,
            name,
            generics,
            fields,
        }))
    }

    fn enumeration(
        &mut self,
        exposure: (bool, bool),
        name: String,
        generics: Vec<Generic>,
    ) -> Result<Statement, Finding> {
        let open = self.expect("{")?;
        if self.newlines() == 0 {
            return Err(open.fault(Code::Format));
        }
        let mut variants = Vec::new();
        while self.peek().is_some_and(|tok| !tok.symbol("}")) {
            let decorators = self.decorators()?;
            let label = self.word()?.text.clone();
            let payloads = if self.peek().is_some_and(|tok| tok.symbol("(")) {
                self.bump();
                let list = self.speclist(")")?;
                self.expect(")")?;
                list
            } else {
                Vec::new()
            };
            self.delimit()?;
            variants.push(Variant {
                decorators,
                name: label,
                payloads,
            });
        }
        self.expect("}")?;
        Ok(Statement::Enum(Enumeration {
            decorators: Vec::new(),
            public: exposure.0,
            dynamic: exposure.1,
            name,
            generics,
            variants,
        }))
    }

    fn contract(
        &mut self,
        exposure: (bool, bool),
        name: String,
        generics: Vec<Generic>,
    ) -> Result<Statement, Finding> {
        let open = self.expect("{")?;
        if self.newlines() == 0 {
            return Err(open.fault(Code::Format));
        }
        let mut methods = Vec::new();
        while self.peek().is_some_and(|tok| !tok.symbol("}")) {
            let asynchronous = self.take("async");
            if !self.take("fn") {
                return Err(self.fault(Code::Signature));
            }
            let method = self.word()?.text.clone();
            let inputs = self.parameters()?;
            let output = if self.peek().is_some_and(|tok| tok.symbol("->")) {
                self.bump();
                Some(self.spec()?)
            } else {
                None
            };
            self.delimit()?;
            methods.push(Requirement {
                name: method,
                asynchronous,
                inputs,
                output,
            });
        }
        self.expect("}")?;
        Ok(Statement::Interface(Contract {
            public: exposure.0,
            dynamic: exposure.1,
            name,
            generics,
            methods,
        }))
    }

    fn delimit(&mut self) -> Result<(), Finding> {
        if self.peek().is_some_and(|tok| tok.symbol(",")) {
            return Err(self.peek().unwrap().fault(Code::Model));
        }
        if self.newlines() == 0 && !self.peek().is_some_and(closes) {
            return Err(self.fault(Code::Model));
        }
        Ok(())
    }
}

fn closes(tok: &Token) -> bool {
    tok.symbol("}")
}
