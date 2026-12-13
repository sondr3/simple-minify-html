use super::rcdata::minify_rcdata;
use crate::ast::{Bytes, EMPTY, ElementKind, Event, ScriptOrStyleLang};
use crate::entity::encode::write_encoded;
use crate::minify::Ctx;
use crate::minify::bang::minify_bang;
use crate::minify::comment::minify_comment;
use crate::minify::css::minify_css;
use crate::minify::doctype::minify_doctype;
use crate::minify::element::{can_self_close_svg_element, consume_if_empty, minify_element_start, starts_with_row};
use crate::minify::instruction::minify_instruction;
use crate::minify::js::minify_js;
use crate::parse::Parser;
use crate::spec::tag::ns::Namespace;
use crate::spec::tag::omission::{can_omit_as_before, can_omit_as_last_node};
use crate::spec::tag::whitespace::{WhitespaceMinification, get_whitespace_minification_for_tag};
use crate::whitespace::{collapse_whitespace, is_all_whitespace, left_trim, right_trim, trimmed};

// The content of an element, or of the document, that is being minified.
struct Content<'s> {
	// The element this is the content of, empty if none.
	parent: Bytes<'s>,
	descendant_of_pre: bool,
	whitespace: &'static WhitespaceMinification,
	// Whether there has been any text or element in the content yet.
	found_first_text_or_elem: bool,
	// The name of the last element seen, whether or not there was text after it.
	previous_sibling_element_name: Bytes<'s>,
}

impl<'s> Content<'s> {
	fn new(parent: Bytes<'s>, ns: Namespace, descendant_of_pre: bool) -> Self {
		Content {
			whitespace: get_whitespace_minification_for_tag(ns, &parent, descendant_of_pre),
			parent,
			descendant_of_pre,
			found_first_text_or_elem: false,
			previous_sibling_element_name: EMPTY,
		}
	}
}

// Whether no more text or elements come before the end of the content that is being read.
fn is_last_text_or_elem(parser: &mut Parser) -> bool {
	let mut ahead = 0;
	loop {
		match parser.peek(ahead) {
			Some(Event::Bang { .. } | Event::Comment { .. } | Event::Doctype { .. } | Event::Instruction { .. }) => {
				ahead += 1;
			}
			Some(Event::End { .. }) | None => return true,
			Some(_) => return false,
		}
	}
}

// Whether the closing tag of the element `name` in `parent`, which was just read, can be omitted
// given what comes after it.
fn can_omit_closing_tag(parser: &mut Parser, parent: &Content, name: &[u8]) -> bool {
	let mut ahead = 0;
	loop {
		match parser.peek(ahead) {
			Some(Event::Bang { .. } | Event::Comment { .. } | Event::Doctype { .. } | Event::Instruction { .. }) => {}
			// Text that is removed. It doesn't count as removed if it is by being trimmed.
			Some(Event::Text { value }) if parent.whitespace.destroy_whole && is_all_whitespace(value) => {}
			// The next text or element is an element.
			Some(Event::Start { name: next, .. }) => return can_omit_as_before(name, next),
			// The element is the last text or element.
			Some(Event::End { .. }) | None => return can_omit_as_last_node(&parent.parent, name),
			Some(_) => return false,
		};
		ahead += 1;
	}
}

/// Minifies the document that `parser` reads.
///
/// What comes after a piece of the document decides how it is minified, like whitespace that is
/// only removed at the end of an element. That is looked at ahead of time instead of building a
/// tree. The elements that are open are kept on a stack of our own, so that deeply nested ones
/// can't overflow the call stack.
// TODO Document or fix: even though bangs/comments/etc. don't affect layout, we don't collapse/destroy-whole/trim combined text nodes across bangs/comments/etc., as that's too complex and is ambiguous about which nodes should whitespace be deleted from.
pub fn minify_content(ctx: &Ctx, out: &mut Vec<u8>, mut parser: Parser) {
	let config = ctx.config;
	let mut stack = vec![Content::new(EMPTY, Namespace::Html, false)];
	// The attributes of the element at hand, kept around so that there is no allocation for each element.
	let mut attrs = Vec::new();
	while let Some(event) = parser.next() {
		let content = stack.last_mut().expect("there is always the content of the document");
		match event {
			Event::Bang { code, ended } => minify_bang(config, out, &code, ended),
			Event::Comment { code, ended } => minify_comment(config, out, &code, ended),
			Event::Doctype { ended } => minify_doctype(out, ended),
			Event::Start { attributes, mut kind, name, namespace } => {
				content.found_first_text_or_elem = true;
				if kind == ElementKind::Open
					&& namespace == Namespace::Svg
					&& can_self_close_svg_element(&name)
					&& consume_if_empty(&mut parser)
				{
					kind = ElementKind::SelfClosing;
				};
				let starts_with_row = kind == ElementKind::Open
					&& namespace == Namespace::Html
					&& name.as_ref() == b"tbody"
					&& starts_with_row(&mut parser, content.descendant_of_pre);
				let ns_of_children = minify_element_start(
					ctx,
					out,
					&mut attrs,
					namespace,
					&content.parent,
					&content.previous_sibling_element_name,
					starts_with_row,
					&name,
					attributes,
					kind,
				);
				if kind == ElementKind::Open {
					let descendant_of_pre =
						content.descendant_of_pre || (namespace == Namespace::Html && name.as_ref() == b"pre");
					stack.push(Content::new(name, ns_of_children, descendant_of_pre));
				} else {
					content.previous_sibling_element_name = name;
				};
			}
			Event::End { omitted } => {
				let Content { parent: name, .. } = stack.pop().expect("only an open element ends");
				let content = stack.last_mut().expect("the content of the document doesn't end");
				if !omitted && (config.keep_closing_tags || !can_omit_closing_tag(&mut parser, content, &name)) {
					out.extend_from_slice(b"</");
					out.extend_from_slice(&name);
					out.push(b'>');
				};
				content.previous_sibling_element_name = name;
			}
			Event::Instruction { code, ended } => minify_instruction(config, out, &code, ended),
			Event::RcdataContent { typ, text } => minify_rcdata(out, typ, &text),
			Event::ScriptOrStyleContent { code, lang: _ } if code.is_empty() => {}
			Event::ScriptOrStyleContent { code, lang } => match lang {
				ScriptOrStyleLang::CSS => minify_css(out, &code),
				ScriptOrStyleLang::Data => out.extend_from_slice(&code),
				ScriptOrStyleLang::Json => out.extend_from_slice(trimmed(&code)),
				ScriptOrStyleLang::JS => minify_js(out, &code, false),
				ScriptOrStyleLang::JSModule => minify_js(out, &code, true),
			},
			Event::Text { mut value } => {
				let &WhitespaceMinification { collapse, destroy_whole, trim } = content.whitespace;
				if !content.found_first_text_or_elem {
					// This is the first element or text node, and it's a text node.
					content.found_first_text_or_elem = true;
					if trim {
						left_trim(&mut value);
					};
				};
				// The parser is guaranteed to output contiguous text as a single event, so what is next to
				// text (not counting comments/bangs/etc.) is elements.
				if destroy_whole && is_all_whitespace(&value) {
					value = EMPTY;
				} else if collapse {
					collapse_whitespace(&mut value);
				};
				if trim && value.last().is_some_and(u8::is_ascii_whitespace) && is_last_text_or_elem(&mut parser) {
					right_trim(&mut value);
				};
				write_encoded(out, &value, false, true);
			}
		};
	}
}
