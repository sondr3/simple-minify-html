// Rules sourced from https://html.spec.whatwg.org/multipage/syntax.html#syntax-tag-omission.
// TODO Opening tags
//
// What this means in effect while parsing:
// - Given we are processing the content of some element B, which itself is inside A (e.g. <A><B>):
//   - If we see `</C` and B != C:
//     - If C is A or any other open ancestor, B is closed implicitly.
//   - If we see `<C` and maybe B == C:
//     - If `can_omit_as_before(B, C)`, B is closed implicitly.

/// Whether the closing tag of `parent` also closes any `<p>`, `<li>` or `<dd>` still open inside it.
///
/// The parser ignores the closing tag of every other element while one of those is open, or moves
/// nodes around for a formatting element like `<b>`, so their closing tag has to stay in e.g.
/// `<my-card><p>text</p></my-card>` and `<span><p>text</p></span>`.
///
/// Use an empty slice for `parent` if none, where the end of the document closes everything.
fn closing_tag_closes_children(parent: &[u8]) -> bool {
	matches!(
		parent,
		b"" | b"address"
			| b"article"
			| b"aside"
			| b"blockquote"
			| b"body" | b"button"
			| b"caption"
			| b"center"
			| b"dd" | b"details"
			| b"dialog"
			| b"dir" | b"div"
			| b"dl" | b"dt"
			| b"fieldset"
			| b"figcaption"
			| b"figure"
			| b"footer"
			| b"form" | b"h1"
			| b"h2" | b"h3"
			| b"h4" | b"h5"
			| b"h6" | b"header"
			| b"hgroup"
			| b"html" | b"li"
			| b"listing"
			| b"main" | b"marquee"
			| b"menu" | b"nav"
			| b"object"
			| b"ol" | b"pre"
			| b"search"
			| b"section"
			| b"summary"
			| b"td" | b"template"
			| b"th" | b"ul"
	)
}

/// Whether the closing tag of `child` can be omitted if it's the last node of `parent`.
///
/// Use an empty slice for `parent` if no parent.
pub fn can_omit_as_last_node(parent: &[u8], child: &[u8]) -> bool {
	match child {
		b"html" | b"head" | b"body" | b"rt" | b"rp" | b"optgroup" | b"option" | b"tbody" | b"tfoot" | b"tr" | b"td"
		| b"th" => true,
		b"li" | b"dd" | b"p" => closing_tag_closes_children(parent),
		// Including `<dt>` and `<thead>`, which always have something after them.
		_ => false,
	}
}

/// Whether the closing tag of `before` can be omitted if it's immediately followed by an element
/// named `after`.
///
/// Use an empty slice for `before` or `after` if no previous/next sibling element.
pub fn can_omit_as_before(before: &[u8], after: &[u8]) -> bool {
	match before {
		b"head" => after == b"body",
		b"li" => after == b"li",
		b"dt" | b"dd" => matches!(after, b"dt" | b"dd"),
		b"p" => {
			matches!(
				after,
				b"address"
					| b"article" | b"aside"
					| b"blockquote" | b"details"
					| b"div" | b"dl"
					| b"fieldset" | b"figcaption"
					| b"figure" | b"footer"
					| b"form" | b"h1"
					| b"h2" | b"h3" | b"h4"
					| b"h5" | b"h6" | b"header"
					| b"hgroup" | b"hr"
					| b"main" | b"menu"
					| b"nav" | b"ol"
					| b"p" | b"pre" | b"section"
					| b"table" | b"ul"
			)
		}
		b"rt" | b"rp" => matches!(after, b"rt" | b"rp"),
		b"optgroup" => after == b"optgroup",
		b"option" => matches!(after, b"option" | b"optgroup"),
		b"thead" | b"tbody" => matches!(after, b"tbody" | b"tfoot"),
		b"tr" => after == b"tr",
		b"td" | b"th" => matches!(after, b"td" | b"th"),
		_ => false,
	}
}
