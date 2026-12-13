use std::collections::VecDeque;

use astral_html::State;
use rustc_hash::FxHashMap;

use crate::ast::{Attributes, Bytes, EMPTY, ElementKind, Event, RcdataContentType, ScriptOrStyleLang, get_attr};
use crate::parse::tokens::{Token, Tokens};
use crate::spec::script::{is_javascript_mime_type, is_json_script_type};
use crate::spec::tag::ns::Namespace;
use crate::spec::tag::omission::can_omit_as_before;
use crate::spec::tag::void::is_void_tag;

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

// An element whose closing tag hasn't been seen yet.
struct OpenElement<'s> {
	name: Bytes<'s>,
	// The namespace of the content the element is in.
	parent_namespace: Namespace,
}

/// Turns astral-html's tokens into [`Event`]s, which say where elements start and end.
///
/// Nothing is kept of the document but the elements that are open and the events that have been
/// looked at ahead of time with [`Parser::peek`], so there is no tree to build or to nest calls for.
pub struct Parser<'s> {
	tokens: Tokens<'s>,
	peeked: Option<Token<'s>>,
	seen: Seen,
	// The innermost open element is last.
	open: Vec<OpenElement<'s>>,
	// How many elements of each name are open, so that an end tag can be matched against all of
	// its ancestors without walking them.
	open_names: FxHashMap<Bytes<'s>, usize>,
	// The namespace of the content of the innermost open element.
	ns: Namespace,
	// Text that more text may follow. Due to dropped malformed code, it's possible for two or more text tokens to be
	// contiguous, and they must always get merged into one event.
	text: Option<Bytes<'s>>,
	// Events that are ready, oldest first.
	events: VecDeque<Event<'s>>,
	// Whether the source has been read to its end.
	done: bool,
}

impl<'s> Parser<'s> {
	pub fn new(src: &'s str) -> Self {
		Parser {
			tokens: Tokens::new(src),
			peeked: None,
			seen: Seen::default(),
			open: Vec::new(),
			open_names: FxHashMap::default(),
			ns: Namespace::Html,
			text: None,
			events: VecDeque::new(),
			done: false,
		}
	}

	/// The event that comes `ahead` events after the next one, without consuming any.
	pub fn peek(&mut self, ahead: usize) -> Option<&Event<'s>> {
		while self.events.len() <= ahead && !self.done {
			self.advance();
		}
		self.events.get(ahead)
	}

	/// The next event, which is `None` once the document has ended.
	pub fn next(&mut self) -> Option<Event<'s>> {
		while self.events.is_empty() && !self.done {
			self.advance();
		}
		self.events.pop_front()
	}

	fn fill(&mut self) {
		if self.peeked.is_none() {
			self.peeked = self.tokens.next();
		}
	}

	fn next_token(&mut self) -> Option<Token<'s>> {
		self.fill();
		self.peeked.take()
	}

	// Text before the event can't be followed by more text.
	fn emit(&mut self, event: Event<'s>) {
		if let Some(value) = self.text.take() {
			self.events.push_back(Event::Text { value });
		};
		self.events.push_back(event);
	}

	// Handles the next token, which may or may not lead to events being ready.
	fn advance(&mut self) {
		use ContentType::*;

		self.fill();
		if self.peeked.is_none() && self.open.is_empty() {
			if let Some(value) = self.text.take() {
				self.events.push_back(Event::Text { value });
			};
			self.done = true;
			return;
		};
		// An empty slice if none.
		let parent: &[u8] = self.open.last().map_or(&[], |element| &element.name);
		let typ = match &self.peeked {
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
				let typ = if is_void_tag(name) || parent.is_empty() {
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
			OpeningTag => self.parse_start_tag(),
			// We assume the closing tag has been omitted unless we see one explicitly.
			ClosingTag | OmittedClosingTag => {
				let element = self.open.pop().expect("a tag can only close an open element");
				if typ == ClosingTag {
					let closing_tag = self.next_token();
					debug_assert_eq!(closing_tag, Some(Token::End { name: element.name.clone() }));
				};
				if let Some(count) = self.open_names.get_mut(&element.name) {
					*count -= 1;
					if *count == 0 {
						self.open_names.remove(&element.name);
					}
				};
				self.ns = element.parent_namespace;
				self.emit(Event::End { omitted: typ == OmittedClosingTag });
			}
			IgnoredTag => drop(self.next_token()),
			Leaf => match self.next_token().unwrap() {
				Token::Text(text) => match &mut self.text {
					Some(value) => value.to_mut().extend_from_slice(&text),
					None => self.text = Some(text),
				},
				Token::Comment { code, ended } => self.emit(Event::Comment { code, ended }),
				Token::Bang { code, ended } => self.emit(Event::Bang { code, ended }),
				Token::Doctype { ended } => self.emit(Event::Doctype { ended }),
				Token::Instruction { code } => self.emit(Event::Instruction { code, ended: true }),
				Token::Start { .. } | Token::End { .. } => unreachable!(),
			},
		};
	}

	// An element where the tokenizer only emits text until the matching closing tag, which is
	// consumed as well if there is one.
	fn parse_raw_element(
		&mut self,
		state: State,
		attributes: Attributes<'s>,
		name: Bytes<'s>,
		namespace: Namespace,
		content: impl FnOnce(Bytes<'s>) -> Event<'s>,
	) {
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
		let omitted = !matches!(self.peeked, Some(Token::End { .. }));
		if !omitted {
			let closing_tag = self.next_token();
			debug_assert_eq!(closing_tag, Some(Token::End { name: name.clone() }));
		};
		self.emit(Event::Start { attributes, kind: ElementKind::Open, name, namespace });
		self.events.push_back(content(text));
		self.events.push_back(Event::End { omitted });
	}

	// A start tag must be next.
	fn parse_start_tag(&mut self) {
		let Some(Token::Start { name, attributes, self_closing }) = self.next_token() else {
			unreachable!("parse_start_tag called without a start tag next");
		};

		// Embedded svg and math tags are immediately in their own namespace and must be parsed as such.
		let ns = self.ns.of_element(&name);

		// Only foreign elements can be self closed.
		let kind = if self_closing && ns != Namespace::Html {
			ElementKind::SelfClosing
		} else if is_void_tag(&name) {
			ElementKind::Void
		} else {
			ElementKind::Open
		};
		if kind != ElementKind::Open {
			return self.emit(Event::Start { attributes, kind, name, namespace: ns });
		};

		match (ns, name.as_ref()) {
			(_, b"script") => {
				let lang = match get_attr(&attributes, b"type") {
					Some(typ) if typ.as_slice() == b"module" => ScriptOrStyleLang::JSModule,
					Some(mime) if is_json_script_type(mime.as_slice()) => ScriptOrStyleLang::Json,
					Some(mime) if !is_javascript_mime_type(mime.as_slice()) => ScriptOrStyleLang::Data,
					_ => ScriptOrStyleLang::JS,
				};
				self.parse_raw_element(State::ScriptData, attributes, name, ns, |code| Event::ScriptOrStyleContent {
					code,
					lang,
				})
			}
			(_, b"style") => self.parse_raw_element(State::Rawtext, attributes, name, ns, |code| {
				Event::ScriptOrStyleContent { code, lang: ScriptOrStyleLang::CSS }
			}),
			(Namespace::Html, b"textarea") => self.parse_raw_element(State::Rcdata, attributes, name, ns, |text| {
				Event::RcdataContent { typ: RcdataContentType::Textarea, text }
			}),
			(Namespace::Html, b"title") => self.parse_raw_element(State::Rcdata, attributes, name, ns, |text| {
				Event::RcdataContent { typ: RcdataContentType::Title, text }
			}),
			_ => {
				*self.open_names.entry(name.clone()).or_default() += 1;
				let parent_namespace = std::mem::replace(&mut self.ns, ns.of_children(&name, &attributes));
				self.open.push(OpenElement { name: name.clone(), parent_namespace });
				self.emit(Event::Start { attributes, kind, name, namespace: ns });
			}
		}
	}
}
