use crate::ast::{AttrVal, Bytes, ElementKind, Event};
use crate::parse::Parser;
use crate::parse::tokens::Token;
use crate::spec::tag::ns::Namespace;

fn attr(name: &[u8], value: &[u8]) -> (Bytes<'static>, AttrVal<'static>) {
	let value = AttrVal { value: value.to_vec().into(), quote: None };
	(name.to_vec().into(), value)
}

#[test]
fn test_parse_tag() {
	let mut parser = Parser::new(
		r###"<input type


				 =
			"password"  "a"  = "  b  "   :cd  /e /=fg 	= /\h /i/ /j/k/l m=n=o q==\r/s/ / t] = /u  / w=//>"###,
	);
	let tag = parser.next_token().unwrap();
	assert_eq!(
		tag,
		Token::Start {
			attributes: vec![
				attr(b"type", b"password"),
				attr(b"\"a\"", b"  b  "),
				attr(b":cd", b""),
				attr(b"e", b""),
				attr(b"=fg", b"/\\h"),
				attr(b"i", b""),
				attr(b"j", b""),
				attr(b"k", b""),
				attr(b"l", b""),
				attr(b"m", b"n=o"),
				attr(b"q", b"=\\r/s/"),
				attr(b"t]", b"/u"),
				attr(b"w", b"//"),
			],
			name: b"input".to_vec().into(),
			self_closing: false,
		}
	);
}

#[test]
fn test_parse_element() {
	let mut parser = Parser::new(r#"<a b=\"c\">d<br>e</a>"#);
	let events = std::iter::from_fn(|| parser.next()).collect::<Vec<_>>();
	assert_eq!(
		events,
		vec![
			Event::Start {
				attributes: vec![attr(b"b", br#"\"c\""#),],
				kind: ElementKind::Open,
				name: b"a".to_vec().into(),
				namespace: Namespace::Html,
			},
			Event::Text { value: b"d".to_vec().into() },
			Event::Start {
				attributes: vec![],
				kind: ElementKind::Void,
				name: b"br".to_vec().into(),
				namespace: Namespace::Html,
			},
			Event::Text { value: b"e".to_vec().into() },
			Event::End { omitted: false },
		]
	);
}

#[test]
fn test_peek() {
	let mut parser = Parser::new("a<p>b</p>");
	assert_eq!(parser.peek(2), Some(&Event::Text { value: b"b".as_slice().into() }));
	assert_eq!(parser.peek(0), Some(&Event::Text { value: b"a".as_slice().into() }));
	assert_eq!(parser.peek(3), Some(&Event::End { omitted: false }));
	assert_eq!(parser.peek(4), None);
	assert_eq!(std::iter::from_fn(|| parser.next()).count(), 4);
	assert_eq!(parser.peek(0), None);
}
