#[cfg(feature = "css")]
use std::str::from_utf8;

#[cfg(feature = "css")]
use lightningcss::stylesheet::{MinifyOptions, ParserOptions, PrinterOptions, StyleAttribute};

use crate::ast::Bytes;
use crate::entity::encode::{may_need_encoding, write_encoded};
use crate::minify::Ctx;
use crate::spec::attr::attribute_minification;
use crate::spec::script::is_javascript_mime_type;
use crate::spec::tag::ns::Namespace;
use crate::whitespace::{collapse_css_whitespace, collapse_whitespace, left_trim, remove_all_whitespace, right_trim};

#[derive(Copy, Clone, PartialEq, Eq)]
enum Quote {
	Double,
	Single,
	None,
}

impl Quote {
	fn as_bytes(self) -> &'static [u8] {
		match self {
			Quote::Double => b"\"",
			Quote::Single => b"'",
			Quote::None => b"",
		}
	}

	// What `c` has to be written as in a value quoted like this, if not as is. To pass validation,
	// entities MUST end with a semicolon.
	fn escape(self, c: u8) -> Option<&'static [u8]> {
		Some(match (self, c) {
			(Quote::Double | Quote::None, b'"') => b"&#34;",
			(Quote::Single | Quote::None, b'\'') => b"&#39;",
			// Whitespace would end an unquoted value. The others must be encoded too if spec compliance
			// is required.
			(Quote::None, b'\t') => b"&#9;",
			(Quote::None, b'\n') => b"&#10;",
			(Quote::None, b'\x0c') => b"&#12;",
			(Quote::None, b'\r') => b"&#13;",
			(Quote::None, b' ') => b"&#32;",
			(Quote::None, b'=') => b"&#61;",
			(Quote::None, b'`') => b"&#96;",
			(Quote::None, b'<') => b"&lt;",
			(Quote::None, b'>') => b"&gt;",
			_ => return None,
		})
	}
}

/// An attribute value and how to quote it. Nothing is escaped until it is written, so that a
/// value that has nothing to escape is never copied.
pub struct AttrMinifiedValue<'s> {
	quote: Quote,
	// Without what `quote` needs to be escaped.
	data: Bytes<'s>,
	// How long the value is when it is written.
	len: usize,
}

impl<'s> AttrMinifiedValue<'s> {
	#[cfg(test)]
	fn new(quote: Quote, data: Bytes<'s>) -> Self {
		let escaped = data.iter().filter_map(|&c| quote.escape(c)).map(|escape| escape.len() - 1).sum::<usize>();
		let len = 2 * quote.as_bytes().len() + data.len() + escaped;
		AttrMinifiedValue { quote, data, len }
	}

	pub fn quoted(&self) -> bool {
		self.quote != Quote::None
	}

	pub fn len(&self) -> usize {
		self.len
	}

	pub fn out(&self, out: &mut Vec<u8>) {
		let quote = self.quote.as_bytes();
		out.extend_from_slice(quote);
		if self.len == 2 * quote.len() + self.data.len() {
			// Nothing to escape.
			out.extend_from_slice(&self.data);
		} else {
			for &c in self.data.iter() {
				match self.quote.escape(c) {
					Some(escape) => out.extend_from_slice(escape),
					None => out.push(c),
				}
			}
		};
		out.extend_from_slice(quote);
	}

	#[cfg(test)]
	pub fn str(&self) -> String {
		let mut out = Vec::with_capacity(self.len());
		self.out(&mut out);
		String::from_utf8(out).unwrap()
	}
}

#[cfg(test)]
pub fn encode_using_double_quotes(val: &[u8]) -> AttrMinifiedValue<'_> {
	AttrMinifiedValue::new(Quote::Double, val.into())
}

#[cfg(test)]
pub fn encode_using_single_quotes(val: &[u8]) -> AttrMinifiedValue<'_> {
	AttrMinifiedValue::new(Quote::Single, val.into())
}

#[cfg(test)]
pub fn encode_unquoted(val: &[u8]) -> AttrMinifiedValue<'_> {
	AttrMinifiedValue::new(Quote::None, val.into())
}

pub enum AttrMinified<'s> {
	Redundant,
	NoValue,
	Value(AttrMinifiedValue<'s>),
}

impl AttrMinified<'_> {
	pub fn quoted(&self) -> bool {
		matches!(self, AttrMinified::Value(value) if value.quoted())
	}
}

/// How long `value` is when written in double quotes, in single quotes and without quotes.
///
/// This is what `Quote::escape` says, but for all of them in a single pass over the value.
pub fn quoted_lengths(value: &[u8]) -> (usize, usize, usize) {
	let (mut double, mut single, mut unquoted) = (2 + value.len(), 2 + value.len(), value.len());
	for &c in value.iter() {
		match c {
			b'"' => {
				double += 4;
				unquoted += 4;
			}
			b'\'' => {
				single += 4;
				unquoted += 4;
			}
			b'\t' | b'<' | b'>' => unquoted += 3,
			b'\n' | b'\x0c' | b'\r' | b' ' | b'=' | b'`' => unquoted += 4,
			_ => {}
		}
	}
	(double, single, unquoted)
}

pub fn minify_attr<'s>(
	ctx: &Ctx,
	ns: Namespace,
	tag: &[u8],
	// True if element is <meta> and has an attribute `name` equal to `viewport`.
	is_meta_viewport: bool,
	name: &[u8],
	mut value_raw: Bytes<'s>,
) -> AttrMinified<'s> {
	let config = ctx.config;
	let attr_config = attribute_minification(ns, tag, name);

	// A missing `target` means the current browsing context, unless a `<base>` says otherwise.
	if !ctx.has_base
		&& ns == Namespace::Html
		&& name == b"target"
		&& matches!(tag, b"a" | b"area" | b"form")
		&& (value_raw.is_empty() || value_raw.eq_ignore_ascii_case(b"_self"))
	{
		return AttrMinified::Redundant;
	};

	let do_not_omit = config.keep_input_type_text_attr
		&& tag == b"input"
		&& name == b"type"
		&& value_raw.eq_ignore_ascii_case(b"text");

	let should_collapse = attr_config.collapse;
	let should_trim = attr_config.trim;
	let should_lowercase = attr_config.case_insensitive;
	// `hidden="until-found"` is the one value of `hidden` that doesn't mean plain hidden.
	let is_boolean = attr_config.boolean && !(name == b"hidden" && value_raw.eq_ignore_ascii_case(b"until-found"));
	// An attribute can have both redundant_if_empty and default_value, which means it has two default values: "" and default_value.
	let redundant_if_empty = attr_config.redundant_if_empty;
	let default_value = attr_config.default_value;

	if is_meta_viewport {
		remove_all_whitespace(&mut value_raw);
	} else {
		// Trim before checking is_boolean as the entire attribute could be redundant post-minification.
		if should_trim {
			right_trim(&mut value_raw);
			left_trim(&mut value_raw);
		};
		if should_collapse {
			collapse_whitespace(&mut value_raw);
		};
		if attr_config.collapse_css {
			collapse_css_whitespace(&mut value_raw);
		};
	};

	#[cfg(feature = "css")]
	if name == b"style" {
		let result = match StyleAttribute::parse(
			from_utf8(&value_raw).expect("`style` attribute value contains non-UTF-8"),
			ParserOptions::default(),
		) {
			Ok(mut sty) => {
				sty.minify(MinifyOptions::default());
				let popt = PrinterOptions { minify: true, ..Default::default() };
				match sty.to_css(popt) {
					Ok(out) => Some(out.code),
					// TODO Collect error as warning.
					Err(_err) => None,
				}
			}
			// TODO Collect error as warning.
			Err(_err) => None,
		};
		if let Some(min) = result {
			value_raw = min.into_bytes().into();
		};
	}

	// Make lowercase before checking against default value or JAVASCRIPT_MIME_TYPES.
	if should_lowercase && value_raw.iter().any(u8::is_ascii_uppercase) {
		value_raw.to_mut().make_ascii_lowercase();
	};

	if !do_not_omit
		&& ((value_raw.is_empty() && redundant_if_empty)
			|| default_value.is_some_and(|dv| *dv == *value_raw)
			|| (tag == b"script" && name == b"type" && is_javascript_mime_type(&value_raw)))
	{
		return AttrMinified::Redundant;
	};

	if is_boolean || value_raw.is_empty() {
		return AttrMinified::NoValue;
	};

	if may_need_encoding(&value_raw) {
		let mut encoded = Vec::with_capacity(value_raw.len() + 8);
		write_encoded(&mut encoded, &value_raw, true, false);
		value_raw = encoded.into();
	};

	let (double, single, unquoted) = quoted_lengths(&value_raw);

	// When lengths are equal, prefer double quotes to all and single quotes to unquoted.
	let (mut quote, mut len) = (Quote::Double, double);
	if single < len {
		(quote, len) = (Quote::Single, single);
	};
	if unquoted < len {
		(quote, len) = (Quote::None, unquoted);
	};
	AttrMinified::Value(AttrMinifiedValue { quote, data: value_raw, len })
}
