use crate::spec::tag::ns::Namespace;

pub struct WhitespaceMinification {
	pub collapse: bool,
	pub destroy_whole: bool,
	pub trim: bool,
}

static CONTENT: &WhitespaceMinification = &WhitespaceMinification { collapse: true, destroy_whole: false, trim: true };

static CONTENT_FIRST: &WhitespaceMinification =
	&WhitespaceMinification { collapse: true, destroy_whole: false, trim: true };

static FORMATTING: &WhitespaceMinification =
	&WhitespaceMinification { collapse: true, destroy_whole: false, trim: false };

static LAYOUT: &WhitespaceMinification = &WhitespaceMinification { collapse: true, destroy_whole: true, trim: true };

static WHITESPACE_SENSITIVE: &WhitespaceMinification =
	&WhitespaceMinification { collapse: false, destroy_whole: false, trim: false };

static ROOT: &WhitespaceMinification = &WhitespaceMinification { collapse: true, destroy_whole: true, trim: true };

static DEFAULT_HTML: &WhitespaceMinification =
	&WhitespaceMinification { collapse: true, destroy_whole: false, trim: false };

// SVG 2 spec requires unknown elements to be treated like <g>:
// https://www.w3.org/TR/SVG2/struct.html#UnknownElement.
static DEFAULT_SVG: &WhitespaceMinification =
	&WhitespaceMinification { collapse: true, destroy_whole: true, trim: true };

// Formatting tags are sourced from https://developer.mozilla.org/en-US/docs/Web/HTML/Element#Inline_text_semantics.
// Differences to tags listed in table at above URL: -br, +del, +ins.
fn html_tag(tag_name: &[u8]) -> &'static WhitespaceMinification {
	match tag_name {
		b"address" | b"audio" | b"button" | b"canvas" | b"caption" | b"figcaption" | b"h1" | b"h2" | b"h3" | b"h4"
		| b"h5" | b"h6" | b"legend" | b"meter" | b"object" | b"option" | b"p" | b"summary" | b"video" => CONTENT,
		b"dd" | b"details" | b"dt" | b"iframe" | b"label" | b"li" | b"noscript" | b"output" | b"progress" | b"slot"
		| b"td" | b"template" | b"th" => CONTENT_FIRST,
		b"a" | b"abbr" | b"b" | b"bdi" | b"bdo" | b"cite" | b"data" | b"del" | b"dfn" | b"em" | b"i" | b"ins"
		| b"kbd" | b"mark" | b"q" | b"rp" | b"rt" | b"rtc" | b"ruby" | b"s" | b"samp" | b"small" | b"span"
		| b"strong" | b"sub" | b"sup" | b"time" | b"u" | b"var" | b"wbr" => FORMATTING,
		b"article" | b"aside" | b"blockquote" | b"body" | b"colgroup" | b"datalist" | b"dialog" | b"div" | b"dl"
		| b"fieldset" | b"figure" | b"footer" | b"form" | b"head" | b"header" | b"hgroup" | b"html" | b"main"
		| b"map" | b"menu" | b"nav" | b"ol" | b"optgroup" | b"picture" | b"section" | b"select" | b"table"
		| b"tbody" | b"tfoot" | b"thead" | b"tr" | b"ul" => LAYOUT,
		b"textarea" | b"code" | b"pre" => WHITESPACE_SENSITIVE,
		_ => DEFAULT_HTML,
	}
}

// Tag names are lowercased by the parser, so they are lowercase here too. Every other element is
// a layout tag, which is what the default is.
fn svg_tag(tag_name: &[u8]) -> &'static WhitespaceMinification {
	match tag_name {
		b"desc" | b"text" | b"title" => CONTENT,
		b"a" | b"altglyph" | b"tspan" | b"textpath" | b"tref" => FORMATTING,
		_ => DEFAULT_SVG,
	}
}

pub fn get_whitespace_minification_for_tag(
	ns: Namespace,
	// Use empty slice if root.
	tag_name: &[u8],
	descendant_of_pre: bool,
) -> &'static WhitespaceMinification {
	match ns {
		// MathML has no rules of its own, and its names don't clash with those of HTML.
		Namespace::Html | Namespace::MathMl => {
			if descendant_of_pre {
				WHITESPACE_SENSITIVE
			} else if tag_name.is_empty() {
				ROOT
			} else {
				html_tag(tag_name)
			}
		}
		Namespace::Svg => svg_tag(tag_name),
	}
}
