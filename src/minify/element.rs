use std::borrow::Cow;

use crate::ast::{AttrVal, Attributes, Bytes, ElementKind, Event, get_attr};
use crate::minify::Ctx;
use crate::minify::attr::{AttrMinified, minify_attr};
use crate::parse::Parser;
use crate::spec::tag::ns::Namespace;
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
pub fn can_self_close_svg_element(name: &[u8]) -> bool {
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

/// Whether the content of an element starts with a `<tr>`, which is what lets the start tag of a
/// `<tbody>` be left out.
pub fn starts_with_row(parser: &mut Parser, descendant_of_pre: bool) -> bool {
	// Whitespace before the row is removed.
	let whitespace =
		!descendant_of_pre && matches!(parser.peek(0), Some(Event::Text { value }) if is_all_whitespace(value));
	matches!(
		parser.peek(usize::from(whitespace)),
		Some(Event::Start { name, namespace: Namespace::Html, .. }) if name.as_ref() == b"tr"
	)
}

/// Whether an element has a closing tag and nothing but whitespace before it, in which case all
/// of it is consumed. This is what lets an SVG element be written as `<name/>`.
pub fn consume_if_empty(parser: &mut Parser) -> bool {
	let whitespace = matches!(parser.peek(0), Some(Event::Text { value }) if is_all_whitespace(value));
	let empty = matches!(parser.peek(usize::from(whitespace)), Some(Event::End { omitted: false }));
	if empty {
		for _ in 0..=usize::from(whitespace) {
			parser.next();
		}
	};
	empty
}

/// Writes the opening tag of an element, and gives the namespace of its content. The caller has
/// to minify that and write the closing tag, as none of it is known yet.
#[allow(clippy::too_many_arguments)]
pub fn minify_element_start<'s>(
	ctx: &Ctx,
	out: &mut Vec<u8>,
	// What is in it is of no use, it is only passed for its allocation.
	attrs: &mut Vec<(Bytes<'s>, AttrMinified<'s>)>,
	ns: Namespace,
	// Use an empty slice if none.
	parent: &[u8],
	// Use an empty slice if there is no element before this one in the parent.
	previous_sibling_element_tag_name: &[u8],
	// Whether the content of the element starts with a `<tr>`, only needed for a `<tbody>`.
	starts_with_row: bool,
	tag_name: &[u8],
	mut attributes: Attributes<'s>,
	kind: ElementKind,
) -> Namespace {
	let config = ctx.config;
	let is_html = ns == Namespace::Html;

	if is_html
		&& tag_name == b"meta"
		&& let Some(charset) = meta_content_type_charset(&attributes)
	{
		attributes = vec![(Cow::Borrowed(b"charset".as_slice()), AttrVal { quote: None, value: Cow::Owned(charset) })];
	};

	let ns_of_children = ns.of_children(tag_name, &attributes);

	let drop_empty_value = is_html && tag_name == b"input" && input_value_defaults_to_empty(&attributes);

	// Output quoted attributes, followed by unquoted, to optimise space omission between attributes.
	attrs.clear();

	let is_meta_viewport = tag_name == b"meta"
		&& get_attr(&attributes, b"name").filter(|a| a.value.eq_ignore_ascii_case(b"viewport")).is_some();

	for (name, value) in attributes {
		if drop_empty_value && name.as_ref() == b"value" && value.value.is_empty() {
			continue;
		};
		match minify_attr(ctx, ns, tag_name, is_meta_viewport, &name, value.value) {
			AttrMinified::Redundant => {}
			attr => {
				debug_assert!(!matches!(&attr, AttrMinified::Value(v) if v.len() == 0));
				attrs.push((name, attr));
			}
		};
	}

	// Determinism.
	attrs.sort_unstable_by(|a, b| (!a.1.quoted(), &a.0).cmp(&(!b.1.quoted(), &b.0)));

	// Attributes list could become empty after minification, so check opening tag omission eligibility after attributes minification.
	let has_attributes = !attrs.is_empty();
	let can_omit_opening_tag = is_html
		&& !has_attributes
		&& match tag_name {
			b"html" | b"head" => !config.keep_html_and_head_opening_tags,
			// It is implied by a `<tr>`, as long as the parser isn't already in another table section or in a row
			// at that point.
			b"tbody" => {
				starts_with_row
					&& parent == b"table"
					&& matches!(previous_sibling_element_tag_name, b"" | b"caption" | b"colgroup")
			}
			_ => false,
		};
	if !can_omit_opening_tag {
		out.push(b'<');
		out.extend_from_slice(tag_name);

		for (name, value) in attrs.iter() {
			out.push(b' ');
			out.extend_from_slice(name);
			if let AttrMinified::Value(v) = value {
				out.push(b'=');
				v.out(out);
			};
		}

		if kind == ElementKind::SelfClosing {
			// Write a space only if the last attribute is unquoted.
			if attrs.last().is_some_and(|(_, value)| !value.quoted()) {
				out.push(b' ');
			};
			out.push(b'/');
		};
		out.push(b'>');
	}

	ns_of_children
}
