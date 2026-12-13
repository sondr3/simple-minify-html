mod helpers;

use std::str::from_utf8;

use crate::config::Config;
use crate::minify;
#[cfg(feature = "css")]
use crate::tests::helpers::create_common_css_test_data;
#[cfg(feature = "js")]
use crate::tests::helpers::create_common_js_test_data;
use crate::tests::helpers::create_common_test_data;

pub fn eval_with_config(src: &'static [u8], expected: &'static [u8], config: Config) {
	let min = minify(&src, Some(config)).unwrap();
	assert_eq!(from_utf8(&min).unwrap(), from_utf8(expected).unwrap(),);
}

#[cfg(feature = "js")]
pub fn eval_with_js_min(src: &'static [u8], expected: &'static [u8]) -> () {
	let config = Config::new();
	eval_with_config(src, expected, config);
}

#[cfg(feature = "css")]
pub fn eval_with_css_min(src: &'static [u8], expected: &'static [u8]) -> () {
	let config = Config::new();
	eval_with_config(src, expected, config);
}

pub fn eval(src: &'static [u8], expected: &'static [u8]) {
	let mut config = Config::new();
	// Most common tests assume the following minifications aren't done.
	config.keep_html_and_head_opening_tags = true;
	eval_with_config(src, expected, config);
}

// NOTE: This is different to `eval` as that enables `keep_html_and_head_opening_tags`.
fn eval_without_keep_html_head(src: &'static [u8], expected: &'static [u8]) -> () {
	eval_with_config(src, expected, Config::new());
}

#[test]
fn test_common() {
	for (a, b) in create_common_test_data() {
		eval(a, b);
	}
	#[cfg(feature = "css")]
	for (a, b) in create_common_css_test_data() {
		eval_with_css_min(a, b);
	}
	#[cfg(feature = "js")]
	for (a, b) in create_common_js_test_data() {
		eval_with_js_min(a, b);
	}
}

#[test]
fn test_keep_ssi_comments() {
	eval(b"<!--#include >", b"");
	let mut config = Config::default();
	config.keep_ssi_comments = true;
	eval_with_config(b"<!--#include >", b"<!--#include >", config);
}

#[test]
fn test_keep_input_type_text_attr() {
	eval(b"<input type=\"text\">", b"<input>");
	let mut config = Config::default();
	config.keep_input_type_text_attr = true;
	eval_with_config(b"<input type=\"TExt\">", b"<input type=text>", config);
}

#[test]
fn test_removal_of_empty_closing_tag() {
	eval(b"<body><p>1</><p>2</body>", b"<body><p>1<p>2");
}

#[test]
fn test_parsing_extra_head_tag() {
	// Extra `<head>` in `<label>` should be dropped, so whitespace around `<head>` should be joined and therefore trimmed due to `<label>` whitespace rules.
	eval(
		b"<html><head><meta><head><link><head><body><label>  <pre> </pre> <head>  </label>",
		b"<html><head><meta><link><body><label><pre> </pre></label>",
	);
	// Same as above except it's a `</head>`, which should get reinterpreted as a `<head>`.
	eval(
		b"<html><head><meta><head><link><head><body><label>  <pre> </pre> </head>  </label>",
		b"<html><head><meta><link><body><label><pre> </pre></label>",
	);
	// `<head>` gets implicitly closed by `<body>`, so any following `</head>` should be ignored. (They should be anyway, since `</head>` would not be a valid closing tag.)
	eval(b"<html><head><body><label> </head> </label>", b"<html><head><body><label></label>");
}

#[test]
fn test_removal_of_html_and_head_opening_tags() {
	// Even though `<head>` is dropped, it's still parsed, so its content is still subject to `<head>` whitespace minification rules.
	eval_without_keep_html_head(b"<!DOCTYPE html><html><head>  <meta> <body>", b"<!doctype html><meta><body>");
	// The tag should not be dropped if it has attributes.
	eval_without_keep_html_head(
		b"<!DOCTYPE html><html lang=en><head>  <meta> <body>",
		b"<!doctype html><html lang=en><meta><body>",
	);
	// The tag should be dropped if it has no attributes after minification.
	eval_without_keep_html_head(
		b"<!DOCTYPE html><html style='  '><head>  <meta> <body>",
		b"<!doctype html><meta><body>",
	);
}

#[test]
fn test_unmatched_closing_tag() {
	eval(b"Hello</p>Goodbye", b"HelloGoodbye");
	eval(b"Hello<br></br>Goodbye", b"Hello<br>Goodbye");
	eval(b"<div>Hello</p>Goodbye", b"<div>HelloGoodbye");
	eval(b"<ul><li>a</p>", b"<ul><li>a");
	eval(b"<ul><li><rt>a</p>", b"<ul><li><rt>a");
	eval(b"<html><head><body><ul><li><rt>a</p>", b"<html><head><body><ul><li><rt>a");
}

#[test]
fn test_attr_whatwg_unquoted_value_minification() {
	eval(b"<a b==></a>", br#"<a b="="></a>"#);
	eval(br#"<a b=`'"<<==/`/></a>"#, br#"<a b="`'&#34;<<==/`/"></a>"#);
}

#[test]
fn test_alt_attr_minification() {
	eval(br#"<img alt="  ">"#, br#"<img alt="  ">"#);
	eval(br#"<img alt=" ">"#, br#"<img alt=" ">"#);
	eval(br#"<img alt="">"#, br#"<img alt>"#);
	eval(br#"<img alt=''>"#, br#"<img alt>"#);
	eval(br#"<img alt>"#, br#"<img alt>"#);
	eval(br#"<x-any-tag alt>"#, br#"<x-any-tag alt>"#);
}

#[test]
fn test_viewport_attr_minification() {
	eval(
		b"<meta name=viewport content='width=device-width, initial-scale=1'>",
		br#"<meta content="width=device-width,initial-scale=1" name=viewport>"#,
	);
}

#[test]
#[cfg(feature = "css")]
fn test_style_attr_minification() {
	eval_with_css_min(br#"<div style="color: yellow;"></div>"#, br#"<div style=color:#ff0></div>"#);
	// `style` attributes are removed if fully minified away.
	eval_with_css_min(br#"<div style="  /*  */   "></div>"#, br#"<div></div>"#);
}

#[test]
fn test_doctype_minification() {
	eval(br#"<!doctype html SYSTEM "about:legacy-compat">"#, br#"<!doctype html>"#)
}

fn eval_default(src: &'static [u8], expected: &'static [u8]) {
	eval_with_config(src, expected, Config::new());
}

#[test]
fn test_source_ending_inside_a_token() {
	// Tags, comments and instructions that never end are dropped.
	eval_default(b"<div class=\"a", b"");
	eval_default(b"<div class=a", b"");
	eval_default(b"<!-- unterminated", b"");
	eval_default(b"<?php unterminated", b"");
	// Bangs and doctypes are kept, without adding the missing `>`.
	eval_default(b"<!bang unterminated", b"<!bang unterminated");
	eval_default(b"<!doctype html", b"<!doctype html");
	eval_default(b"<p>a<!", b"<p>a<!");
	eval_default(b"<p>a<!-", b"<p>a<!-");
	// A `<` that doesn't start anything is text.
	eval_default(b"<p>a<", b"<p>a&lt;");
	eval_default(b"<p>a</", b"<p>a&lt;/");
}

#[test]
fn test_attribute_parsing() {
	// The first attribute wins if there are duplicates.
	eval_default(b"<a x=1 x=2 X=3>", b"<a x=1>");
	eval_default(b"<DIV ID=A>x</Div>", b"<div id=A>x</div>");
	eval_default(b"<a b='c\"d' e=\"f'g\" h=i>", b"<a b='c\"d' e=\"f'g\" h=i>");
	// A slash at the end of an unquoted value is part of the value.
	eval_default(b"<img src=x/>", b"<img src=x/>");
	eval_default(b"<svg><circle r=1/></svg>", b"<svg><circle r=1/></svg>");
	// Newlines are normalised.
	eval_default(b"<p title=\"\r\nq\">", b"<p title=\"\nq\">");
	eval_default(
		b"<a href=a&amp=b&copy;&notit;&ampx>&amp&ampx&#x41;&#65&#xD800;&unknown;",
		b"<a href=\"a&amp=b\xc2\xa9&notit;&ampx\">&&xAA\xef\xbf\xbd&unknown;",
	);
}

#[test]
fn test_bangs_comments_and_instructions() {
	eval_default(b"a\r\nb<!foo>\r\n<!--c-->\r\n<?php x ?>\r\n", b"a b<!foo><?php x ?>");
	eval_default(b"\xc3\xa6\xc3\xb8<!bang>\xc3\xa5<?pi d?>z", b"\xc3\xa6\xc3\xb8<!bang>\xc3\xa5<?pi d?>z");
	eval_default(b"<?xml version=\"1.0\"?><p>", b"<?xml version=\"1.0\"?><p>");
	eval_default(b"<![CDATA[x]]>y", b"<![CDATA[x]]>y");
}

#[test]
fn test_script_and_rcdata_content() {
	// Escaped script content doesn't end at the first `</script>`. Not JavaScript, so that the
	// content is kept as is with the `js` feature.
	eval_default(
		b"<script type=text/plain><!--<script></script>--></script><b>x",
		b"<script type=text/plain><!--<script></script>--></script><b>x",
	);
	eval_default(b"<script type=text/plain>if (a</b) {}</script>", b"<script type=text/plain>if (a</b) {}</script>");
	eval_default(b"<textarea>\n&lt;b&gt;</TEXTAREA>x", b"<textarea>\n<b></textarea>x");
	// `</title<` doesn't end the title.
	eval_default(b"<title>a</title</title>", b"<title>a&lt;/title</title>");
	// `<title>` and `<script>` are ordinary elements in SVG.
	eval_default(
		b"<svg><title>a<b>c</b></title><script/><path d=1 /></svg>",
		b"<svg><title>a<b>c</b></title><script/><path d=1 /></svg>",
	);
	eval_default(b"<plaintext><b>x", b"<plaintext><b>x");
	eval_default(b"<noscript><b>x</b></noscript>", b"<noscript><b>x</b></noscript>");
	eval_default(b"<iframe><b>x</b></iframe>", b"<iframe><b>x</b></iframe>");
}

#[test]
fn test_malformed_tags() {
	eval_default(b"<div></ div x=\">\">5", b"<div>\">5");
	eval_default(b"<p>a</>b</p x=\">\">c", b"<p>ab</p>c");
	eval_default(b"<div>< /div>< span><1>", b"<div>&lt; /div>&lt; span>&lt;1>");
	eval_default(b"<x:a:b:--d09>t</x:a:b:--d09>", b"<x:a:b:--d09>t</x:a:b:--d09>");
	eval_default(b"<br></br><p></p></p>", b"<br><p>");
}

#[test]
fn test_attribute_whitespace() {
	// Whitespace in lists of tokens is irrelevant.
	eval(
		b"<img srcset=\" a.png 1x,\n   b.png 2x \" sizes=\"(min-width: 1px)   10px\">",
		b"<img sizes=\"(min-width: 1px) 10px\" srcset=\"a.png 1x, b.png 2x\">",
	);
	eval(b"<link imagesrcset=\"a.png 1x,\n  b.png 2x\">", b"<link imagesrcset=\"a.png 1x, b.png 2x\">");
	// It is kept where it is part of the value.
	eval(b"<input placeholder=\"a  b\" title=\" c  d \">", b"<input placeholder=\"a  b\" title=\" c  d \">");
}

#[cfg(not(feature = "css"))]
#[test]
fn test_style_attribute_whitespace() {
	eval(
		b"<div style=\"  --a: calc(1 *\n      2);\n   color: red  \"></div>",
		b"<div style=\"--a: calc(1 * 2); color: red\"></div>",
	);
	eval(b"<svg><g style=\"fill:  red\"><path d=a /></g></svg>", b"<svg><g style=\"fill: red\"><path d=a /></g></svg>");
	// Strings are kept as they are.
	eval(b"<div style=\"content:  'a  b';  color: red\"></div>", b"<div style=\"content: 'a  b'; color: red\"></div>");
	eval(b"<div style='font-family:  \"A  B\"'></div>", b"<div style='font-family: \"A  B\"'></div>");
	// A newline ends a string that was never closed.
	eval(b"<div style=\"a: 'b\n  c:  d\"></div>", b"<div style=\"a: 'b\n c: d\"></div>");
	// Comments and escapes are left alone.
	eval(b"<div style=\"a:  b /* ' */\"></div>", b"<div style=\"a:  b /* ' */\"></div>");
	eval(b"<div style=\"a:  \\41  b\"></div>", b"<div style=\"a:  \\41  b\"></div>");
}

#[test]
fn test_meta_charset() {
	eval(b"<meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\">", b"<meta charset=utf-8>");
	eval(b"<meta content='text/html;CHARSET = \"UTF-8\"' http-equiv=content-type>", b"<meta charset=UTF-8>");
	// Only when that is all the element does and the encoding is clear.
	eval(
		b"<meta http-equiv=content-type content=\"text/html; charset=utf-8\" id=a>",
		b"<meta content=\"text/html; charset=utf-8\" http-equiv=content-type id=a>",
	);
	eval(b"<meta http-equiv=content-type content=text/html>", b"<meta content=text/html http-equiv=content-type>");
	eval(
		b"<meta http-equiv=content-type content=\"text/html; charset=\">",
		b"<meta content=\"text/html; charset=\" http-equiv=content-type>",
	);
	eval(
		b"<meta http-equiv=refresh content=\"0; url=?charset=utf-8\">",
		b"<meta content=\"0; url=?charset=utf-8\" http-equiv=refresh>",
	);
	eval(b"<meta name=a content=\"charset=utf-8\">", b"<meta content=\"charset=utf-8\" name=a>");
}

#[test]
fn test_svg_self_closing() {
	eval(
		b"<svg><path d=\"M0 0\"></path><g>\n</g><rect width=1></rect></svg>",
		b"<svg><path d=\"M0 0\"/><g/><rect width=1 /></svg>",
	);
	eval(
		b"<svg><clipPath id=a><circle r=1></circle></clipPath><feBlend></feBlend></svg>",
		b"<svg><clippath id=a><circle r=1 /></clippath><feblend/></svg>",
	);
	// Elements with content, or where whitespace is content, keep their tags.
	eval(
		b"<svg><g><path/></g><text> </text><tspan></tspan></svg>",
		b"<svg><g><path/></g><text></text><tspan></tspan></svg>",
	);
	// Names that aren't known SVG elements may end up as HTML elements, which can't be self closed.
	eval(b"<svg><div></div><a></a><title></title></svg>", b"<svg><div></div><a></a><title></title></svg>");
	// HTML inside SVG is HTML.
	eval(
		b"<svg><foreignObject><path></path><div> a  <b>b</b> </div></foreignObject></svg>",
		b"<svg><foreignobject><path></path><div>a <b>b</b></div></foreignobject></svg>",
	);
	eval(
		b"<svg><foreignObject><svg><path></path></svg></foreignObject></svg>",
		b"<svg><foreignobject><svg><path/></svg></foreignobject></svg>",
	);
	// Outside of SVG nothing changes.
	eval(b"<path></path><g></g>", b"<path></path><g></g>");
}

#[test]
fn test_tbody_opening_tag_omission() {
	eval(b"<table><tbody><tr><td>a</td></tr></tbody></table>", b"<table><tr><td>a</table>");
	eval(b"<table>\n <tbody>\n  <tr><td>a</td></tr>\n </tbody>\n</table>", b"<table><tr><td>a</table>");
	eval(
		b"<table><caption>c</caption><colgroup><col></colgroup><tbody><tr><td>a</td></tr></tbody></table>",
		b"<table><caption>c</caption><colgroup><col></colgroup><tr><td>a</table>",
	);
	// Not when it has attributes or doesn't start with a row.
	eval(b"<table><tbody class=a><tr><td>a</td></tr></tbody></table>", b"<table><tbody class=a><tr><td>a</table>");
	eval(b"<table><tbody></tbody></table>", b"<table><tbody></table>");
	eval(b"<table><tbody><!--a--><tr><td>a</td></tr></tbody></table>", b"<table><tbody><tr><td>a</table>");
	eval(
		b"<table><tbody><script></script><tr><td>a</td></tr></tbody></table>",
		b"<table><tbody><script></script><tr><td>a</table>",
	);
	// Not when the row would end up in the section or implied section before it.
	eval(
		b"<table><thead><tr><th>a</th></tr></thead><tbody><tr><td>b</td></tr></tbody></table>",
		b"<table><thead><tr><th>a<tbody><tr><td>b</table>",
	);
	eval(
		b"<table><tbody><tr><td>a</td></tr></tbody><tbody><tr><td>b</td></tr></tbody></table>",
		b"<table><tr><td>a<tbody><tr><td>b</table>",
	);
	eval(
		b"<table><tr><td>a</td></tr><tbody><tr><td>b</td></tr></tbody></table>",
		b"<table><tr><td>a</tr><tbody><tr><td>b</table>",
	);
	// Only in a table.
	eval(b"<div><tbody><tr><td>a</td></tr></tbody></div>", b"<div><tbody><tr><td>a</div>");
}

#[test]
fn test_json_script_whitespace() {
	eval(
		b"<script type=\"application/ld+json\">\n  {\"a\": 1}\n </script>",
		b"<script type=application/ld+json>{\"a\": 1}</script>",
	);
	eval(b"<script type=importmap> {} </script>", b"<script type=importmap>{}</script>");
	// Other data blocks are kept as they are.
	eval(b"<script type=text/template> <b> </script>", b"<script type=text/template> <b> </script>");
}

#[test]
fn test_closing_tag_of_ancestor() {
	// A closing tag closes everything still open inside its element.
	eval(b"<table><tr><td>x</table><p>after</p>", b"<table><tr><td>x</table><p>after");
	eval(b"<ul><li><p>a</ul><div>after</div>", b"<ul><li><p>a</ul><div>after</div>");
	eval(
		b"<select><optgroup label=g><option>a</select><p>after</p>",
		b"<select><optgroup label=g><option>a</select><p>after",
	);
	eval(b"<dl><dt>a<dd><p>b</dl><p>after</p>", b"<dl><dt>a<dd><p>b</dl><p>after");
	eval(b"<table><tr><td>a<tr><td>b</td></tr></table><p>after</p>", b"<table><tr><td>a<tr><td>b</table><p>after");
	eval(b"<div><span>a</div>b", b"<div><span>a</div>b");
	eval(b"<div><div><span><b>a</div>b</div>c", b"<div><div><span><b>a</div>b</div>c");
	// A closing tag without an open element is still dropped.
	eval(b"<div><span>a</p>b</span></div>", b"<div><span>ab</span></div>");
	eval(b"<div><p>a</p></div></p>b", b"<div><p>a</div>b");
}

#[test]
fn test_closing_tag_omission_as_last_node_needs_closing_parent() {
	eval(b"<div><p>a</p></div>b", b"<div><p>a</div>b");
	eval(b"<ul><li>a</li></ul>b", b"<ul><li>a</ul>b");
	eval(b"<dl><dt>a</dt><dd>b</dd></dl>c", b"<dl><dt>a<dd>b</dl>c");
	eval(b"<td><p>a</p></td>", b"<td><p>a");
	// The closing tag of these parents doesn't close a `<p>`, `<li>` or `<dd>`.
	eval(b"<my-card><p>a</p></my-card>b", b"<my-card><p>a</p></my-card>b");
	eval(b"<span><p>a</p></span>b", b"<span><p>a</p></span>b");
	eval(b"<b><p>a</p></b>b", b"<b><p>a</p></b>b");
	eval(b"<a href=x><li>a</li></a>b", b"<a href=x><li>a</li></a>b");
	eval(b"<my-list><li>a</li><li>b</li></my-list>c", b"<my-list><li>a<li>b</li></my-list>c");
	eval(b"<slot><dd>a</dd></slot>b", b"<slot><dd>a</dd></slot>b");
	// These aren't affected.
	eval(b"<my-select><option>a</option></my-select>b", b"<my-select><option>a</my-select>b");
}

#[test]
fn test_mathml() {
	// Elements can be self closed, which must be kept as they would stay open otherwise.
	eval(b"<math><mspace/><mi>x</mi></math><p>after</p>", b"<math><mspace/><mi>x</mi></math><p>after");
	eval(b"<math/><p>after</p>", b"<math/><p>after");
	eval(
		b"<math><mrow><mi>x</mi><mspace width=1em /><mo>+</mo></mrow></math>",
		b"<math><mrow><mi>x</mi><mspace width=1em /><mo>+</mo></mrow></math>",
	);
	eval(
		b"<math><semantics><mi>x</mi><annotation-xml encoding=MathML-Content><apply><plus/><ci>x</ci></apply></annotation-xml></semantics></math>",
		b"<math><semantics><mi>x</mi><annotation-xml encoding=MathML-Content><apply><plus/><ci>x</ci></apply></annotation-xml></semantics></math>",
	);
	// Token elements and `<annotation-xml>` saying so hold HTML, where only void elements end at their tag.
	eval(b"<math><mtext><b/>x</b></mtext></math>", b"<math><mtext><b>x</b></mtext></math>");
	eval(
		b"<math><annotation-xml encoding=\"Text/HTML\"><p>a</p><input disabled=x></annotation-xml></math>",
		b"<math><annotation-xml encoding=Text/HTML><p>a</p><input disabled></annotation-xml></math>",
	);
	// Attributes are not minified as those of HTML.
	eval(
		b"<math><mfenced open=\"[\" close=\"]\"><mi>x</mi></mfenced></math>",
		b"<math><mfenced close=] open=[><mi>x</mi></mfenced></math>",
	);
}

#[test]
fn test_svg_text_whitespace() {
	// Whitespace between the children of formatting elements with mixed case names is content.
	eval(
		b"<svg><text><textPath href=#p><tspan>A</tspan> <tspan>B</tspan></textPath></text></svg>",
		b"<svg><text><textpath href=#p><tspan>A</tspan> <tspan>B</tspan></textpath></text></svg>",
	);
	eval(
		b"<svg><linearGradient id=a>  <stop offset=0 />  </linearGradient></svg>",
		b"<svg><lineargradient id=a><stop offset=0 /></lineargradient></svg>",
	);
}

#[test]
fn test_deeply_nested_elements() {
	// Far deeper than what fits on the call stack with a call per level, even more so on a small one.
	let depth = 200_000;
	let run = move || {
		let mut src = "<div>".repeat(depth);
		src.push('a');
		assert_eq!(minify(src.as_bytes(), None).unwrap(), src.as_bytes());
		src.push_str(&"</div>".repeat(depth));
		assert_eq!(minify(src.as_bytes(), None).unwrap(), src.as_bytes());

		let mut out = Vec::new();
		crate::canonicalize(&mut out, src.as_bytes()).unwrap();
		assert_eq!(out, src.as_bytes());
	};
	std::thread::Builder::new().stack_size(64 * 1024).spawn(run).unwrap().join().unwrap();
}

#[test]
fn test_source_that_is_not_utf8() {
	// Latin-1, which would be corrupted if it was minified as UTF-8.
	let src = b"<meta charset=iso-8859-1><p>caf\xe9</p>";
	let Err(crate::Error::InvalidUtf8(err)) = minify(src, None) else {
		panic!("source that is not UTF-8 was minified");
	};
	assert_eq!(err.valid_up_to(), 31);

	let mut out = Vec::new();
	let err = crate::canonicalize(&mut out, src).unwrap_err();
	assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
	assert!(out.is_empty());

	assert_eq!(minify("<p>caf\u{e9}</p>".as_bytes(), None).unwrap(), "<p>caf\u{e9}".as_bytes());
}

#[test]
fn test_collapse_whitespace() {
	use std::borrow::Cow;

	use crate::whitespace::collapse_whitespace;

	for (src, expected) in [
		("", ""),
		("a b", "a b"),
		(" a b ", " a b "),
		("a  b", "a b"),
		("a\nb", "a b"),
		("a \nb", "a b"),
		("a\n b", "a b"),
		("\n", " "),
		(" \t\n\x0c\r ", " "),
		("  a \t b\r\n\r\nc  ", " a b c "),
		("a b\u{a0} c\td", "a b\u{a0} c d"),
	] {
		let mut borrowed = Cow::Borrowed(src.as_bytes());
		collapse_whitespace(&mut borrowed);
		assert_eq!(borrowed, expected.as_bytes(), "borrowed {src:?}");
		// Nothing is copied unless something changes.
		assert_eq!(matches!(borrowed, Cow::Borrowed(_)), src == expected, "borrowed {src:?}");

		let mut owned = Cow::Owned(src.as_bytes().to_vec());
		collapse_whitespace(&mut owned);
		assert_eq!(owned, expected.as_bytes(), "owned {src:?}");
	}
}
