use simplex::{Code, Finding, Kind, Token};

#[repr(C)]
struct Bytes {
    data: *const u8,
    size: usize,
}

#[repr(C)]
struct Span {
    tag: usize,
    end: usize,
}

unsafe extern "C" {
    #[link_name = "sx$app$scan$scan"]
    fn scan(source: Bytes, offset: usize, spaced: bool) -> Span;
}

fn classify(tag: usize) -> Result<Option<Kind>, Code> {
    match tag {
        1 => Ok(None),
        2 => Ok(Some(Kind::Newline)),
        3 => Ok(Some(Kind::Word)),
        4 => Ok(Some(Kind::Number)),
        5 => Ok(Some(Kind::Symbol)),
        6 => Ok(Some(Kind::Text)),
        7 => Ok(Some(Kind::Byte)),
        8 => Err(Code::Character),
        9 => Err(Code::Literal),
        10 => Err(Code::Comment),
        11 => Err(Code::Semicolon),
        12 => Err(Code::Singleword),
        13 => Err(Code::If),
        14 => Err(Code::While),
        15 => Err(Code::Return),
        16 => Err(Code::Exception),
        17 => Err(Code::Declaration),
        18 => Err(Code::Import),
        19 => Err(Code::Visibility),
        20 => Err(Code::Barrel),
        21 => Err(Code::Macro),
        22 => Err(Code::Assignment),
        23 => Err(Code::Lifetime),
        _ => panic!("unknown native scanner tag {tag}"),
    }
}

pub(crate) fn tokens(source: &str) -> Result<Vec<Token>, Finding> {
    let (mut offset, mut line, mut column) = (0, 1, 1);
    let mut spaced = true;
    let mut tokens = Vec::new();
    loop {
        let bytes = Bytes {
            data: source.as_ptr(),
            size: source.len(),
        };
        let span = unsafe { scan(bytes, offset, spaced) };
        if span.tag == 0 {
            assert_eq!((offset, span.end), (source.len(), source.len()));
            return Ok(tokens);
        }
        assert!(offset < span.end && span.end <= source.len());
        let kind = classify(span.tag).map_err(|code| Finding { code, line, column })?;
        if let Some(kind) = kind {
            tokens.push(Token {
                kind,
                text: source[offset..span.end].to_owned(),
                line,
                column,
                spaced,
            });
        }
        spaced = matches!(kind, None | Some(Kind::Newline));
        if kind == Some(Kind::Newline) {
            line += 1;
            column = 1;
        } else {
            column += span.end - offset;
        }
        offset = span.end;
    }
}
