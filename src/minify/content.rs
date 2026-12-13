use std::iter::Enumerate;
use std::sync::LazyLock;
use std::vec::IntoIter;

use aho_corasick::{AhoCorasickBuilder, AhoCorasickKind};

use super::rcdata::minify_rcdata;
use crate::ast::{Bytes, EMPTY, NodeData, ScriptOrStyleLang};
use crate::entity::encode::encode_entities;
use crate::minify::Ctx;
use crate::minify::bang::minify_bang;
use crate::minify::comment::minify_comment;
use crate::minify::css::minify_css;
use crate::minify::doctype::minify_doctype;
use crate::minify::element::{ElementContent, minify_element_start};
use crate::minify::instruction::minify_instruction;
use crate::minify::js::minify_js;
use crate::pattern::Replacer;
use crate::spec::tag::ns::Namespace;
use crate::spec::tag::whitespace::{WhitespaceMinification, get_whitespace_minification_for_tag};
use crate::whitespace::{collapse_whitespace, is_all_whitespace, left_trim, right_trim, trimmed};

fn build_whatwg_chevron_replacer() -> Replacer {
	Replacer::new(AhoCorasickBuilder::new().kind(Some(AhoCorasickKind::DFA)).build(["<"]).unwrap(), vec!["&lt;".into()])
}

static WHATWG_CHEVRON_REPLACER: LazyLock<Replacer> = LazyLock::new(build_whatwg_chevron_replacer);

// The content of an element, or of the document, that is being minified.
struct Content<'s> {
	// The element this is the content of, empty if none.
	parent: Bytes<'s>,
	descendant_of_pre: bool,
	// Whether the closing tag of the parent has to be written after its content.
	closing_tag: bool,
	nodes: Enumerate<IntoIter<NodeData<'s>>>,
	index_of_last_nonempty_text_or_elem: isize,
	// The name of the last element seen, whether or not there was text after it.
	previous_sibling_element_name: Bytes<'s>,
}

impl<'s> Content<'s> {
	// Minifies the whitespace of the text in `nodes` and tells elements what follows them.
	fn new(
		parent: Bytes<'s>,
		ns: Namespace,
		descendant_of_pre: bool,
		closing_tag: bool,
		mut nodes: Vec<NodeData<'s>>,
	) -> Self {
		let &WhitespaceMinification { collapse, destroy_whole, trim } =
			get_whitespace_minification_for_tag(ns, &parent, descendant_of_pre);

		// TODO Document or fix: even though bangs/comments/etc. don't affect layout, we don't collapse/destroy-whole/trim combined text nodes across bangs/comments/etc., as that's too complex and is ambiguous about which nodes should whitespace be deleted from.
		let mut found_first_text_or_elem = false;
		let mut index_of_last_nonempty_text_or_elem: isize = -1;
		let mut index_of_last_text_or_elem: isize = -1;
		for i in 0..nodes.len() {
			let (previous_nodes, next_nodes) = nodes.split_at_mut(i);
			let n = &mut next_nodes[0];
			match n {
				NodeData::Element { name, .. } => {
					if index_of_last_nonempty_text_or_elem > -1
						&& let NodeData::Element { next_sibling_element_name, .. } =
							&mut previous_nodes[index_of_last_nonempty_text_or_elem as usize]
					{
						debug_assert!(next_sibling_element_name.is_empty());
						next_sibling_element_name.clone_from(name);
					};
					found_first_text_or_elem = true;
					index_of_last_nonempty_text_or_elem = i as isize;
					index_of_last_text_or_elem = i as isize;
				}
				NodeData::Text { value } => {
					if !found_first_text_or_elem {
						// This is the first element or text node, and it's a text node.
						found_first_text_or_elem = true;
						if trim {
							left_trim(value);
						};
					};
					// Our parser is guaranteed to output contiguous text as a single node,
					// so the adjacent nodes to a text node (not counting comments/bangs/etc.) should be elements.
					// TODO debug_assert this and add tests.
					if destroy_whole && is_all_whitespace(value) {
						*value = EMPTY;
					} else if collapse {
						collapse_whitespace(value);
					};
					// Set AFTER processing.
					index_of_last_text_or_elem = i as isize;
					if !value.is_empty() {
						index_of_last_nonempty_text_or_elem = i as isize;
					};
				}
				_ => {}
			};
		}
		if trim
			&& index_of_last_text_or_elem > -1
			&& let NodeData::Text { value } = nodes.get_mut(index_of_last_text_or_elem as usize).unwrap()
		{
			right_trim(value);
		}

		Content {
			parent,
			descendant_of_pre,
			closing_tag,
			nodes: nodes.into_iter().enumerate(),
			index_of_last_nonempty_text_or_elem,
			previous_sibling_element_name: EMPTY,
		}
	}
}

/// Minifies the top level nodes of a document.
///
/// Content that is being minified is kept on a stack of our own instead of recursing, so that
/// deeply nested elements can't overflow the call stack.
pub fn minify_content(ctx: &Ctx, out: &mut Vec<u8>, nodes: Vec<NodeData>) {
	let cfg = ctx.cfg;
	let mut stack = vec![Content::new(EMPTY, Namespace::Html, false, false, nodes)];
	while let Some(content) = stack.last_mut() {
		let Some((i, c)) = content.nodes.next() else {
			// The content is done, so the element it belongs to is too.
			let Content { parent, closing_tag, .. } = stack.pop().expect("there is content");
			if closing_tag {
				out.extend_from_slice(b"</");
				out.extend_from_slice(&parent);
				out.push(b'>');
			};
			if let Some(content) = stack.last_mut() {
				content.previous_sibling_element_name = parent;
			};
			continue;
		};
		match c {
			NodeData::Bang { code, ended } => minify_bang(cfg, out, &code, ended),
			NodeData::Comment { code, ended } => minify_comment(cfg, out, &code, ended),
			NodeData::Doctype { ended } => minify_doctype(out, ended),
			NodeData::Element {
				attributes,
				children,
				closing_tag,
				name,
				namespace: child_ns,
				next_sibling_element_name,
			} => {
				let element = minify_element_start(
					ctx,
					out,
					content.descendant_of_pre,
					child_ns,
					&content.parent,
					&content.previous_sibling_element_name,
					&next_sibling_element_name,
					(i as isize) == content.index_of_last_nonempty_text_or_elem,
					&name,
					attributes,
					closing_tag,
					children,
				);
				match element {
					Some(ElementContent { children, namespace, descendant_of_pre, closing_tag }) => {
						stack.push(Content::new(name, namespace, descendant_of_pre, closing_tag, children));
					}
					None => content.previous_sibling_element_name = name,
				};
			}
			NodeData::Instruction { code, ended } => minify_instruction(cfg, out, &code, ended),
			NodeData::RcdataContent { typ, text } => minify_rcdata(out, typ, &text),
			NodeData::ScriptOrStyleContent { code, lang: _ } if code.is_empty() => {}
			NodeData::ScriptOrStyleContent { code, lang } => match lang {
				ScriptOrStyleLang::CSS => minify_css(out, &code),
				ScriptOrStyleLang::Data => out.extend_from_slice(&code),
				ScriptOrStyleLang::Json => out.extend_from_slice(trimmed(&code)),
				ScriptOrStyleLang::JS => minify_js(out, &code, false),
				ScriptOrStyleLang::JSModule => minify_js(out, &code, true),
			},
			NodeData::Text { value } => {
				let min = encode_entities(&value, false);
				let min = WHATWG_CHEVRON_REPLACER.replace_all(&min);
				out.extend_from_slice(&min);
			}
		};
	}
}
