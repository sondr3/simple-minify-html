use astral_html::State;
use rustc_hash::FxHashMap;

use crate::ast::{
	Attributes, Bytes, EMPTY, ElementClosingTag, NodeData, RcdataContentType, ScriptOrStyleLang, get_attr,
};
use crate::parse::tokens::{Token, Tokens};
use crate::spec::script::{JAVASCRIPT_MIME_TYPES, is_json_script_type};
use crate::spec::tag::ns::Namespace;
use crate::spec::tag::omission::can_omit_as_before;
use crate::spec::tag::void::VOID_TAGS;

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
	fn maybe_ignore_html_head_body(&mut self, typ: ContentType, parent: &[u8], name: &[u8]) -> ContentType {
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

// What a start tag leads to.
enum Started<'s> {
	// An element that can't have elements as content, with its closing tag if it has one.
	Element(NodeData<'s>),
	// An element that is now open.
	Open { attributes: Attributes<'s>, name: Bytes<'s>, namespace: Namespace },
}

// An element whose closing tag hasn't been seen yet.
struct OpenElement<'s> {
	attributes: Attributes<'s>,
	name: Bytes<'s>,
	namespace: Namespace,
	// The namespace of the content the element is in, and the nodes of it before the element.
	parent_namespace: Namespace,
	previous_siblings: Vec<NodeData<'s>>,
}

/// Builds our tree out of astral-html's tokens.
///
/// Open elements are kept on a stack of our own instead of recursing, so that deeply nested
/// elements can't overflow the call stack.
pub struct Parser<'s> {
	tokens: Tokens<'s>,
	peeked: Option<Token<'s>>,
	seen: Seen,
	// How many elements of each name are open, so that an end tag can be matched against all of
	// its ancestors without walking them.
	open_names: FxHashMap<Bytes<'s>, usize>,
}

impl<'s> Parser<'s> {
	pub fn new(src: &'s str) -> Self {
		Parser { tokens: Tokens::new(src), peeked: None, seen: Seen::default(), open_names: FxHashMap::default() }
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

	/// Parses the whole source into its top level nodes.
	pub fn parse(mut self) -> Vec<NodeData<'s>> {
		use ContentType::*;

		let mut open = Vec::<OpenElement<'s>>::new();
		// The nodes and namespace of the content of the innermost open element.
		let mut nodes = Vec::<NodeData<'s>>::new();
		let mut ns = Namespace::Html;
		loop {
			self.fill();
			// An empty slice if none.
			let parent: &[u8] = open.last().map_or(&[], |element| &element.name);
			let typ = match &self.peeked {
				None if open.is_empty() => break,
				// The end of the source closes everything that is still open.
				None => OmittedClosingTag,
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
					let typ = if VOID_TAGS.contains(name.as_ref()) || parent.is_empty() {
						// Closing tag for void element or without anything to close, drop.
						IgnoredTag
					} else if parent == name.as_ref() {
						ClosingTag
					} else if self.open_names.contains_key(name) {
						// The upcoming closing tag is for an ancestor, so it closes the current element too
						// e.g. `<table><tr><td>(current position)</table>`. It is left for that ancestor.
						OmittedClosingTag
					} else {
						// Closing tag mismatch, drop.
						IgnoredTag
					};
					self.seen.maybe_ignore_html_head_body(typ, parent, name)
				}
				Some(_) => Leaf,
			};
			match typ {
				OpeningTag => match self.parse_start_tag(ns) {
					Started::Element(node) => nodes.push(node),
					Started::Open { attributes, name, namespace } => {
						*self.open_names.entry(name.clone()).or_default() += 1;
						let parent_namespace = std::mem::replace(&mut ns, namespace.of_children(&name, &attributes));
						let previous_siblings = std::mem::take(&mut nodes);
						open.push(OpenElement { attributes, name, namespace, parent_namespace, previous_siblings });
					}
				},
				// We assume the closing tag has been omitted unless we see one explicitly.
				ClosingTag | OmittedClosingTag => {
					let element = open.pop().expect("a tag can only close an open element");
					if typ == ClosingTag {
						let closing_tag = self.next();
						debug_assert_eq!(closing_tag, Some(Token::End { name: element.name.clone() }));
					};
					if let Some(count) = self.open_names.get_mut(&element.name) {
						*count -= 1;
						if *count == 0 {
							self.open_names.remove(&element.name);
						}
					};
					ns = element.parent_namespace;
					let children = std::mem::replace(&mut nodes, element.previous_siblings);
					nodes.push(NodeData::Element {
						attributes: element.attributes,
						children,
						closing_tag: if typ == ClosingTag {
							ElementClosingTag::Present
						} else {
							ElementClosingTag::Omitted
						},
						name: element.name,
						namespace: element.namespace,
						next_sibling_element_name: EMPTY,
					});
				}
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
		nodes
	}

	// Content of elements where the tokenizer only emits text until the matching closing tag,
	// which is consumed as well if there is one.
	fn parse_raw_element(
		&mut self,
		state: State,
		attributes: Attributes<'s>,
		name: Bytes<'s>,
		namespace: Namespace,
		node: impl FnOnce(Bytes<'s>) -> NodeData<'s>,
	) -> NodeData<'s> {
		debug_assert!(self.peeked.is_none());
		self.tokens.set_state(state, &name);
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
		let closing_tag = if matches!(self.peeked, Some(Token::End { .. })) {
			let closing_tag = self.next();
			debug_assert_eq!(closing_tag, Some(Token::End { name: name.clone() }));
			ElementClosingTag::Present
		} else {
			ElementClosingTag::Omitted
		};
		NodeData::Element {
			attributes,
			children: vec![node(text)],
			closing_tag,
			name,
			namespace,
			next_sibling_element_name: EMPTY,
		}
	}

	// A start tag must be next.
	fn parse_start_tag(&mut self, ns: Namespace) -> Started<'s> {
		let Some(Token::Start { name, attributes, self_closing }) = self.next() else {
			unreachable!("parse_start_tag called without a start tag next");
		};

		// Embedded svg and math tags are immediately in their own namespace and must be parsed as such.
		let ns = ns.of_element(&name);

		// Only foreign elements can be self closed.
		let closing_tag = if self_closing && ns != Namespace::Html {
			Some(ElementClosingTag::SelfClosing)
		} else if VOID_TAGS.contains(name.as_ref()) {
			Some(ElementClosingTag::Void)
		} else {
			None
		};
		if let Some(closing_tag) = closing_tag {
			return Started::Element(NodeData::Element {
				attributes,
				children: Vec::new(),
				closing_tag,
				name,
				namespace: ns,
				next_sibling_element_name: EMPTY,
			});
		};

		Started::Element(match (ns, name.as_ref()) {
			(_, b"script") => {
				let lang = match get_attr(&attributes, b"type") {
					Some(typ) if typ.as_slice() == b"module" => ScriptOrStyleLang::JSModule,
					Some(mime) if is_json_script_type(mime.as_slice()) => ScriptOrStyleLang::Json,
					Some(mime) if !JAVASCRIPT_MIME_TYPES.contains(mime.as_slice()) => ScriptOrStyleLang::Data,
					_ => ScriptOrStyleLang::JS,
				};
				self.parse_raw_element(State::ScriptData, attributes, name, ns, |code| NodeData::ScriptOrStyleContent {
					code,
					lang,
				})
			}
			(_, b"style") => self.parse_raw_element(State::Rawtext, attributes, name, ns, |code| {
				NodeData::ScriptOrStyleContent { code, lang: ScriptOrStyleLang::CSS }
			}),
			(Namespace::Html, b"textarea") => self.parse_raw_element(State::Rcdata, attributes, name, ns, |text| {
				NodeData::RcdataContent { typ: RcdataContentType::Textarea, text }
			}),
			(Namespace::Html, b"title") => self.parse_raw_element(State::Rcdata, attributes, name, ns, |text| {
				NodeData::RcdataContent { typ: RcdataContentType::Title, text }
			}),
			_ => return Started::Open { attributes, name, namespace: ns },
		})
	}
}
