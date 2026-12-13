use astral_html::{State, Tokenizer};
use std::borrow::Cow;

use crate::ast::{AttrVal, Attributes, Bytes};

fn bytes(s: Cow<str>) -> Bytes {
    match s {
        Cow::Borrowed(s) => Cow::Borrowed(s.as_bytes()),
        Cow::Owned(s) => Cow::Owned(s.into_bytes()),
    }
}

/// What the tree builder in `parse/mod.rs` consumes. Tag and attribute names are lowercased and
/// character references are already decoded by the tokenizer.
#[derive(Debug, Eq, PartialEq)]
pub enum Token<'s> {
    Start {
        name: Bytes<'s>,
        attributes: Attributes<'s>,
        self_closing: bool,
    },
    End {
        name: Bytes<'s>,
    },
    // Adjacent text tokens may be emitted separately.
    Text(Bytes<'s>),
    // `<!-- ... -->`
    Comment {
        code: Bytes<'s>,
        ended: bool,
    },
    // `<! ... >` that isn't a comment or doctype (a bogus comment as per the spec).
    Bang {
        code: Bytes<'s>,
        ended: bool,
    },
    Doctype {
        ended: bool,
    },
    // `<? ... >`, `code` is everything between `<?` and `>`.
    Instruction {
        code: Bytes<'s>,
    },
}

/// Adapts astral-html's tokens to [`Token`].
///
/// The spec only has comments, but we want to tell `<!-- -->`, `<!x>`, `<?x?>` and `</ x>` apart.
/// The tokenizer has no lookahead, so the source of a token is everything it consumed.
pub struct Tokens<'s> {
    src: &'s str,
    inner: Tokenizer<'s>,
}

impl<'s> Tokens<'s> {
    pub fn new(src: &'s str) -> Self {
        Tokens {
            src,
            inner: Tokenizer::new(src),
        }
    }

    pub fn set_state(&mut self, state: State, last_start_tag: &[u8]) {
        self.inner
            .set_state(state, std::str::from_utf8(last_start_tag).ok());
    }

    // The quote before an attribute's source value, if any.
    fn quote(&self, raw: &str) -> Option<u8> {
        let offset = (raw.as_ptr() as usize).checked_sub(self.src.as_ptr() as usize)?;
        let before = *self.src.as_bytes().get(offset.checked_sub(1)?)?;
        matches!(before, b'"' | b'\'').then_some(before)
    }
}

impl<'s> Iterator for Tokens<'s> {
    type Item = Token<'s>;

    fn next(&mut self) -> Option<Token<'s>> {
        use astral_html::Token as T;

        loop {
            let start = self.inner.position();
            let token = self.inner.next()?;
            let src = self.src;
            let raw = &src[start..self.inner.position()];
            let closed = raw.ends_with('>');
            return Some(match token {
                T::StartTag(tag) => Token::Start {
                    attributes: tag
                        .attributes
                        .into_iter()
                        .map(|attr| {
                            let quote = attr.raw_value.and_then(|raw| self.quote(raw));
                            let value = bytes(attr.value);
                            (bytes(attr.name), AttrVal { quote, value })
                        })
                        .collect(),
                    name: bytes(tag.name),
                    self_closing: tag.self_closing,
                },
                T::EndTag(tag) => Token::End {
                    name: bytes(tag.name),
                },
                T::Text(text) => Token::Text(bytes(text)),
                T::Comment(code) => {
                    let code = bytes(code);
                    if raw.starts_with("<!--") {
                        let ended = raw.ends_with("-->")
                            || raw.ends_with("--!>")
                            || matches!(raw, "<!-->" | "<!--->");
                        Token::Comment { code, ended }
                    } else if raw.starts_with("<!") {
                        Token::Bang {
                            code,
                            ended: closed,
                        }
                    } else if raw.starts_with("<?") && closed {
                        Token::Instruction {
                            code: Cow::Borrowed(&raw.as_bytes()[2..raw.len() - 1]),
                        }
                    } else {
                        // Malformed like `</ div>`, which we drop.
                        continue;
                    }
                }
                T::Doctype(_) => Token::Doctype { ended: closed },
                T::ProcessingInstruction { .. } if closed => Token::Instruction {
                    code: Cow::Borrowed(&raw.as_bytes()[2..raw.len() - 1]),
                },
                T::ProcessingInstruction { .. } => continue,
            });
        }
    }
}
