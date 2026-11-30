use super::Stream;
use super::expr::Form;
use crate::code::{Code, Finding, Kind};
use crate::tree::{Binding, Expression, Generic, Statement};

impl Stream<'_> {
    pub(super) fn take(&mut self, keyword: &str) -> bool {
        if self.peek().is_some_and(|token| token.word(keyword)) {
            self.bump();
            return true;
        }
        false
    }

    pub(super) fn formals(&mut self) -> Result<Vec<Generic>, Finding> {
        if self
            .peek()
            .is_some_and(|token| token.symbol("<") && !token.spaced)
        {
            self.clauses()
        } else {
            Ok(Vec::new())
        }
    }

    pub(super) fn declaration(
        &mut self,
        exposure: (bool, bool),
    ) -> Result<Option<Statement>, Finding> {
        let Some(token) = self.peek().filter(|token| token.kind == Kind::Word) else {
            return Ok(None);
        };
        match token.text.as_str() {
            "struct" | "enum" | "interface" | "type" => self.nominal(exposure),
            "extern" => self.external(exposure),
            "const" | "let" => self.binding(exposure),
            "inline" | "fn" => self.routine(exposure),
            "async"
                if self
                    .ahead(1)
                    .is_some_and(|next| next.word("inline") || next.word("fn")) =>
            {
                self.routine(exposure)
            }
            _ => return Ok(None),
        }
        .map(Some)
    }

    fn binding(&mut self, exposure: (bool, bool)) -> Result<Statement, Finding> {
        let mutable = self.bump().unwrap().word("let");
        let name = self.word()?.text.clone();
        if self.peek().is_some_and(|token| token.symbol(":=")) {
            return Err(self.fault(Code::Declaration));
        }
        let annotation = if self.peek().is_some_and(|token| token.symbol(":")) {
            self.bump();
            Some(self.spec()?)
        } else {
            None
        };
        self.expect("=")?;
        if let Some(token) = self.peek() {
            let code = match token.text.as_str() {
                "import" if exposure.0 => Some(Code::Reexport),
                "import" => Some(Code::Import),
                "dylib" => Some(Code::Boundary),
                _ => None,
            };
            if let Some(code) = code {
                return Err(token.fault(code));
            }
        }
        Ok(Statement::Bind(Binding {
            named: false,
            decorators: Vec::new(),
            public: exposure.0,
            dynamic: exposure.1,
            mutable,
            name,
            annotation,
            value: self.expression(0)?,
        }))
    }

    fn routine(&mut self, exposure: (bool, bool)) -> Result<Statement, Finding> {
        let (name, value) = self.named()?;
        Ok(Statement::Bind(Binding {
            named: true,
            decorators: Vec::new(),
            public: exposure.0,
            dynamic: exposure.1,
            mutable: false,
            name,
            annotation: None,
            value,
        }))
    }

    pub(super) fn named(&mut self) -> Result<(String, Expression), Finding> {
        let asynchronous = self.take("async");
        let form = match self.bump() {
            Some(token) if token.word("inline") => Form::Inline,
            Some(token) if token.word("fn") => Form::Block,
            Some(token) => return Err(token.fault(Code::Signature)),
            None => return Err(self.fault(Code::Signature)),
        };
        let name = self.word()?.text.clone();
        if self.peek().is_some_and(|token| token.symbol(".")) {
            return Err(self.fault(Code::Model));
        }
        let generics = self.formals()?;
        let value = self.function(asynchronous, generics, form)?;
        Ok((name, value))
    }

    pub(super) fn retired(&self) -> Option<Finding> {
        let head = self.peek()?;
        if head.word("var") {
            return Some(head.fault(Code::Declaration));
        }
        let token = self.ahead(1)?;
        if token.symbol(":") {
            return Some(token.fault(Code::Declaration));
        }
        let tail = &self.tokens[self.index + 1..];
        let offset = if token.symbol("<") && !token.spaced {
            tail.iter()
                .take_while(|t| t.kind != Kind::Newline)
                .position(|t| t.symbol(":="))?
        } else if token.symbol(":=") {
            0
        } else {
            return None;
        };
        let code = match tail.get(offset + 1).map(|next| next.text.as_str()) {
            Some("struct" | "interface" | "enum") => Code::Model,
            Some("(" | "async" | "<") => Code::Signature,
            Some("dylib") => Code::Boundary,
            Some("import") => Code::Import,
            _ => Code::Declaration,
        };
        Some(tail[offset].fault(code))
    }
}
