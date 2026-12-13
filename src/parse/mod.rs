use astral_html::State;

use crate::{
    ast::{
        Bytes, EMPTY, ElementClosingTag, NodeData, RcdataContentType, ScriptOrStyleLang, get_attr,
    },
    parse::tokens::{Token, Tokens},
    spec::{
        script::JAVASCRIPT_MIME_TYPES,
        tag::{
            ns::Namespace,
            omission::{can_omit_as_before, can_omit_as_last_node},
            void::VOID_TAGS,
        },
    },
};

#[cfg(test)]
mod tests;
pub mod tokens;

#[derive(Copy, Clone, Eq, PartialEq)]
enum ContentType {
    ClosingTag,
    IgnoredTag,
    OmittedClosingTag,
    OpeningTag,
    // Text, comments, bangs, doctypes and instructions.
    Leaf,
}

#[derive(Default)]
struct Seen {
    html_open: bool,
    head_open: bool,
    head_close: bool,
    body_open: bool,
}

impl Seen {
    fn maybe_ignore_html_head_body(
        &mut self,
        typ: ContentType,
        parent: &[u8],
        name: &[u8],
    ) -> ContentType {
        use ContentType::*;

        let seen = match (typ, name, parent) {
            (OpeningTag, b"html", _) => &mut self.html_open,
            (OpeningTag, b"head", _) => &mut self.head_open,
            (ClosingTag, b"head", _) => &mut self.head_close,
            (OpeningTag, b"body", _) => &mut self.body_open,
            (OmittedClosingTag, _, b"head") => {
                self.head_close = true;
                return typ;
            }
            _ => return typ,
        };
        if *seen {
            IgnoredTag
        } else {
            *seen = true;
            typ
        }
    }
}

pub struct ParsedContent<'s> {
    pub children: Vec<NodeData<'s>>,
    pub closing_tag_omitted: bool,
}

/// Builds our tree out of astral-html's tokens, see `notes/Parsing.md` for the rules.
pub struct Parser<'s> {
    tokens: Tokens<'s>,
    peeked: Option<Token<'s>>,
    seen: Seen,
}

impl<'s> Parser<'s> {
    pub fn new(src: &'s str) -> Self {
        Parser {
            tokens: Tokens::new(src),
            peeked: None,
            seen: Seen::default(),
        }
    }

    fn fill(&mut self) {
        if self.peeked.is_none() {
            self.peeked = self.tokens.next();
        }
    }

    fn next(&mut self) -> Option<Token<'s>> {
        self.fill();
        self.peeked.take()
    }

    // Use empty slice for `grandparent` or `parent` if none.
    pub fn parse_content(
        &mut self,
        ns: Namespace,
        grandparent: &[u8],
        parent: &[u8],
    ) -> ParsedContent<'s> {
        use ContentType::*;

        // We assume the closing tag has been omitted until we see one explicitly before EOF (or it has been omitted as per the spec).
        let mut closing_tag_omitted = true;
        let mut nodes = Vec::<NodeData<'s>>::new();
        loop {
            self.fill();
            let typ = match &self.peeked {
                None => break,
                Some(Token::Start { name, .. }) => {
                    let typ = if can_omit_as_before(parent, name) {
                        // The upcoming opening tag implicitly closes the current element e.g. `<tr><td>(current position)<td>`.
                        OmittedClosingTag
                    } else {
                        OpeningTag
                    };
                    self.seen.maybe_ignore_html_head_body(typ, parent, name)
                }
                Some(Token::End { name }) => {
                    let typ = if grandparent == name.as_ref()
                        && can_omit_as_last_node(grandparent, parent)
                    {
                        // The upcoming closing tag implicitly closes the current element e.g. `<tr><td>(current position)</tr>`.
                        OmittedClosingTag
                    } else if VOID_TAGS.contains(name.as_ref())
                        || parent.is_empty()
                        || parent != name.as_ref()
                    {
                        // Closing tag for void element or closing tag mismatch, drop.
                        IgnoredTag
                    } else {
                        ClosingTag
                    };
                    self.seen.maybe_ignore_html_head_body(typ, parent, name)
                }
                Some(_) => Leaf,
            };
            match typ {
                OpeningTag => nodes.push(self.parse_element(ns, parent)),
                ClosingTag => {
                    closing_tag_omitted = false;
                    break;
                }
                OmittedClosingTag => break,
                IgnoredTag => drop(self.next()),
                Leaf => match self.next().unwrap() {
                    // Due to dropped malformed code, it's possible for two or more text nodes to be contiguous. Ensure they always get merged into one.
                    Token::Text(text) => match nodes.last_mut() {
                        Some(NodeData::Text { value }) => value.to_mut().extend_from_slice(&text),
                        _ => nodes.push(NodeData::Text { value: text }),
                    },
                    Token::Comment { code, ended } => nodes.push(NodeData::Comment { code, ended }),
                    Token::Bang { code, ended } => nodes.push(NodeData::Bang { code, ended }),
                    Token::Doctype { ended } => nodes.push(NodeData::Doctype { ended }),
                    Token::Instruction { code } => {
                        nodes.push(NodeData::Instruction { code, ended: true });
                    }
                    Token::Start { .. } | Token::End { .. } => unreachable!(),
                },
            };
        }
        ParsedContent {
            children: nodes,
            closing_tag_omitted,
        }
    }

    // Content of elements where the tokenizer only emits text until the matching closing tag.
    fn parse_raw_content(
        &mut self,
        state: State,
        name: &[u8],
        node: impl FnOnce(Bytes<'s>) -> NodeData<'s>,
    ) -> ParsedContent<'s> {
        debug_assert!(self.peeked.is_none());
        self.tokens.set_state(state, name);
        let mut text = EMPTY;
        loop {
            self.fill();
            match self.peeked.take() {
                Some(Token::Text(chunk)) if text.is_empty() => text = chunk,
                Some(Token::Text(chunk)) => text.to_mut().extend_from_slice(&chunk),
                other => {
                    self.peeked = other;
                    break;
                }
            }
        }
        self.fill();
        ParsedContent {
            children: vec![node(text)],
            closing_tag_omitted: !matches!(self.peeked, Some(Token::End { .. })),
        }
    }

    // A start tag must be next. `parent` should be an empty slice if it doesn't exist.
    pub fn parse_element(&mut self, ns: Namespace, parent: &[u8]) -> NodeData<'s> {
        let Some(Token::Start {
            name: elem_name,
            attributes,
            self_closing,
        }) = self.next()
        else {
            unreachable!("parse_element called without a start tag next");
        };

        // Embedded svg tags are immediately in the svg namespace and must be parsed as such.
        let ns = if *elem_name == *b"svg" {
            Namespace::Svg
        } else {
            ns
        };

        // Only foreign elements can be self closed.
        let closing_tag = if self_closing && ns != Namespace::Html {
            Some(ElementClosingTag::SelfClosing)
        } else if VOID_TAGS.contains(elem_name.as_ref()) {
            Some(ElementClosingTag::Void)
        } else {
            None
        };
        if let Some(closing_tag) = closing_tag {
            return NodeData::Element {
                attributes,
                children: Vec::new(),
                closing_tag,
                name: elem_name,
                namespace: ns,
                next_sibling_element_name: EMPTY,
            };
        };

        let ParsedContent {
            closing_tag_omitted,
            children,
        } = match (ns, elem_name.as_ref()) {
            (_, b"script") => {
                let lang = match get_attr(&attributes, b"type") {
                    Some(typ) if typ.as_slice() == b"module" => ScriptOrStyleLang::JSModule,
                    Some(mime) if !JAVASCRIPT_MIME_TYPES.contains(mime.as_slice()) => {
                        ScriptOrStyleLang::Data
                    }
                    _ => ScriptOrStyleLang::JS,
                };
                self.parse_raw_content(State::ScriptData, &elem_name, |code| {
                    NodeData::ScriptOrStyleContent { code, lang }
                })
            }
            (_, b"style") => self.parse_raw_content(State::Rawtext, &elem_name, |code| {
                NodeData::ScriptOrStyleContent {
                    code,
                    lang: ScriptOrStyleLang::CSS,
                }
            }),
            (Namespace::Html, b"textarea") => {
                self.parse_raw_content(State::Rcdata, &elem_name, |text| NodeData::RcdataContent {
                    typ: RcdataContentType::Textarea,
                    text,
                })
            }
            (Namespace::Html, b"title") => {
                self.parse_raw_content(State::Rcdata, &elem_name, |text| NodeData::RcdataContent {
                    typ: RcdataContentType::Title,
                    text,
                })
            }
            _ => self.parse_content(ns, parent, &elem_name),
        };

        if !closing_tag_omitted {
            let closing_tag = self.next();
            debug_assert_eq!(
                closing_tag,
                Some(Token::End {
                    name: elem_name.clone()
                })
            );
        };

        NodeData::Element {
            attributes,
            children,
            closing_tag: if closing_tag_omitted {
                ElementClosingTag::Omitted
            } else {
                ElementClosingTag::Present
            },
            name: elem_name,
            namespace: ns,
            next_sibling_element_name: EMPTY,
        }
    }
}
