use std::borrow::Cow;

use crate::ast::{AttrVal, Attributes, Bytes, ElementClosingTag, NodeData, get_attr};
use crate::minify::Ctx;
use crate::minify::attr::{AttrMinified, minify_attr};
use crate::spec::tag::ns::Namespace;
use crate::spec::tag::omission::{can_omit_as_before, can_omit_as_last_node};
use crate::whitespace::is_all_whitespace;

/// The encoding declared by `<meta http-equiv=content-type content=...>`, if that is all the
/// element does, so it can be written as `<meta charset=...>` instead.
///
/// Follows the algorithm for extracting a character encoding from a `meta` element, but gives up
/// on anything that doesn't look like an encoding label.
fn meta_content_type_charset(attributes: &[(Bytes, AttrVal)]) -> Option<Vec<u8>> {
	if attributes.len() != 2 || !get_attr(attributes, b"http-equiv")?.value.eq_ignore_ascii_case(b"content-type") {
		return None;
	}
	let content = get_attr(attributes, b"content")?.as_slice();
	let skip_whitespace = |mut i: usize| {
		while content.get(i).is_some_and(u8::is_ascii_whitespace) {
			i += 1;
		}
		i
	};
	let mut pos = 0;
	let label = loop {
		let found = content[pos..].windows(7).position(|w| w.eq_ignore_ascii_case(b"charset"))?;
		pos = skip_whitespace(pos + found + 7);
		if content.get(pos) != Some(&b'=') {
			continue;
		}
		pos = skip_whitespace(pos + 1);
		let rest = &content[pos..];
		break match rest.first() {
			Some(&q @ (b'"' | b'\'')) => &rest[1..1 + rest[1..].iter().position(|&c| c == q)?],
			_ => &rest[..rest.iter().position(|&c| c.is_ascii_whitespace() || c == b';').unwrap_or(rest.len())],
		};
	};
	let is_label = !label.is_empty() && label.iter().all(|&c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c));
	is_label.then(|| label.to_vec())
}

/// Input types where a missing `value` attribute is the same as an empty one. That is not the
/// case for checkboxes and radio buttons, which then submit `on`, or for buttons, which get a
/// default label.
fn input_value_defaults_to_empty(attributes: &[(Bytes, AttrVal)]) -> bool {
	get_attr(attributes, b"type").is_none_or(|typ| {
		[b"".as_slice(), b"text", b"search", b"tel", b"url", b"email", b"password", b"hidden"]
			.iter()
			.any(|t| typ.value.eq_ignore_ascii_case(t))
	})
}

/// SVG elements that can be written as `<name/>` when they have no content.
///
/// Only names that are always parsed as SVG elements inside `<svg>` are listed, and none where
/// whitespace is content.
fn can_self_close_svg_element(name: &[u8]) -> bool {
	matches!(
		name,
		b"animate"
			| b"animatemotion"
			| b"animatetransform"
			| b"circle"
			| b"clippath"
			| b"defs" | b"ellipse"
			| b"filter"
			| b"g" | b"image"
			| b"line" | b"lineargradient"
			| b"marker"
			| b"mask" | b"mpath"
			| b"path" | b"pattern"
			| b"polygon"
			| b"polyline"
			| b"radialgradient"
			| b"rect" | b"set"
			| b"stop" | b"symbol"
			| b"use" | b"view"
	) || (name.starts_with(b"fe") && name.iter().all(u8::is_ascii_lowercase))
}

/// Whether the start tag of a `<tbody>` without attributes can be left out.
///
/// It is implied by a `<tr>`, as long as the parser isn't already in another table section or in
/// a row at that point.
fn can_omit_tbody_opening_tag(
	descendant_of_pre: bool,
	parent: &[u8],
	previous_sibling: &[u8],
	children: &[NodeData],
) -> bool {
	let first = match children {
		// Whitespace before the row is removed.
		[NodeData::Text { value }, first, ..] if !descendant_of_pre && is_all_whitespace(value) => first,
		[first, ..] => first,
		[] => return false,
	};
	parent == b"table"
		&& matches!(previous_sibling, b"" | b"caption" | b"colgroup")
		&& matches!(first, NodeData::Element { name, namespace: Namespace::Html, .. } if name.as_ref() == b"tr")
}

/// The content of an element whose opening tag has been written.
pub struct ElementContent<'s> {
	pub children: Vec<NodeData<'s>>,
	pub namespace: Namespace,
	pub descendant_of_pre: bool,
	/// Whether the closing tag has to be written after the content.
	pub closing_tag: bool,
}

/// Writes the opening tag of an element, and gives its content if it can have any. The caller
/// has to minify that and write the closing tag, so that nested elements don't nest calls.
#[allow(clippy::too_many_arguments)]
pub fn minify_element_start<'s>(
	ctx: &Ctx,
	out: &mut Vec<u8>,
	descendant_of_pre: bool,
	ns: Namespace,
	// Use an empty slice if none.
	parent: &[u8],
	// Use an empty slice if there is no element before this one in the parent.
	previous_sibling_element_tag_name: &[u8],
	// Use an empty slice if the next element or text sibling node is not an element.
	next_sibling_as_element_tag_name: &[u8],
	// If the last node of the parent is an element and it's this one.
	is_last_child_text_or_element_node: bool,
	tag_name: &[u8],
	mut attributes: Attributes<'s>,
	mut closing_tag: ElementClosingTag,
	mut children: Vec<NodeData<'s>>,
) -> Option<ElementContent<'s>> {
	let cfg = ctx.cfg;
	let is_html = ns == Namespace::Html;

	if is_html
		&& tag_name == b"meta"
		&& let Some(charset) = meta_content_type_charset(&attributes)
	{
		attributes = vec![(Cow::Borrowed(b"charset".as_slice()), AttrVal { quote: None, value: Cow::Owned(charset) })];
	};

	let ns_of_children = ns.of_children(tag_name, &attributes);

	let drop_empty_value = is_html && tag_name == b"input" && input_value_defaults_to_empty(&attributes);

	if ns == Namespace::Svg
		&& closing_tag == ElementClosingTag::Present
		&& can_self_close_svg_element(tag_name)
		&& children.iter().all(|c| matches!(c, NodeData::Text { value } if is_all_whitespace(value)))
	{
		closing_tag = ElementClosingTag::SelfClosing;
		children.clear();
	};

	// Output quoted attributes, followed by unquoted, to optimise space omission between attributes.
	let mut quoted = Vec::new();
	let mut unquoted = Vec::new();

	let is_meta_viewport = tag_name == b"meta"
		&& get_attr(&attributes, b"name").filter(|a| a.value.eq_ignore_ascii_case(b"viewport")).is_some();

	for (name, value) in attributes {
		if drop_empty_value && name.as_ref() == b"value" && value.value.is_empty() {
			continue;
		};
		match minify_attr(ctx, ns, tag_name, is_meta_viewport, &name, value.value) {
			AttrMinified::Redundant => {}
			a @ AttrMinified::NoValue => unquoted.push((name, a)),
			AttrMinified::Value(v) => {
				debug_assert!(v.len() > 0);
				if v.quoted() {
					quoted.push((name, v));
				} else {
					unquoted.push((name, AttrMinified::Value(v)));
				}
			}
		};
	}

	// Determinism.
	quoted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
	unquoted.sort_unstable_by(|a, b| a.0.cmp(&b.0));

	// Attributes list could become empty after minification, so check opening tag omission eligibility after attributes minification.
	let has_attributes = quoted.len() + unquoted.len() > 0;
	let can_omit_opening_tag = is_html
		&& !has_attributes
		&& match tag_name {
			b"html" | b"head" => !cfg.keep_html_and_head_opening_tags,
			b"tbody" => {
				can_omit_tbody_opening_tag(descendant_of_pre, parent, previous_sibling_element_tag_name, &children)
			}
			_ => false,
		};
	let can_omit_closing_tag = !cfg.keep_closing_tags
		&& (can_omit_as_before(tag_name, next_sibling_as_element_tag_name)
			|| (is_last_child_text_or_element_node && can_omit_as_last_node(parent, tag_name)));

	if !can_omit_opening_tag {
		out.push(b'<');
		out.extend_from_slice(tag_name);

		for (name, value) in &quoted {
			out.push(b' ');
			out.extend_from_slice(name);
			out.push(b'=');
			debug_assert!(value.quoted());
			value.out(out);
		}
		for (name, value) in &unquoted {
			out.push(b' ');
			out.extend_from_slice(name);
			if let AttrMinified::Value(v) = value {
				out.push(b'=');
				v.out(out);
			};
		}

		if closing_tag == ElementClosingTag::SelfClosing {
			// Write a space only if the last attribute is unquoted.
			if !unquoted.is_empty() {
				out.push(b' ');
			};
			out.push(b'/');
		};
		out.push(b'>');
	}

	if closing_tag == ElementClosingTag::SelfClosing || closing_tag == ElementClosingTag::Void {
		debug_assert!(children.is_empty());
		return None;
	};

	Some(ElementContent {
		children,
		namespace: ns_of_children,
		descendant_of_pre: descendant_of_pre || (ns == Namespace::Html && tag_name == b"pre"),
		closing_tag: closing_tag == ElementClosingTag::Present && !can_omit_closing_tag,
	})
}
