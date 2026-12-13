use crate::{
    ast::{AttrVal, Bytes, EMPTY, ElementClosingTag, NodeData},
    parse::{Parser, tokens::Token},
    spec::tag::{EMPTY_SLICE, ns::Namespace},
};

fn attr(name: &[u8], value: &[u8]) -> (Bytes<'static>, AttrVal<'static>) {
    let value = AttrVal {
        value: value.to_vec().into(),
        quote: None,
    };
    (name.to_vec().into(), value)
}

#[test]
fn test_parse_tag() {
    let mut parser = Parser::new(
        r###"<input type


				 =
			"password"  "a"  = "  b  "   :cd  /e /=fg 	= /\h /i/ /j/k/l m=n=o q==\r/s/ / t] = /u  / w=//>"###,
    );
    let tag = parser.next().unwrap();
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
    let mut parser = Parser::new(r#"<a b=\"c\"></a>"#);
    let elem = parser.parse_element(Namespace::Html, EMPTY_SLICE);
    assert_eq!(
        elem,
        NodeData::Element {
            attributes: vec![attr(b"b", br#"\"c\""#),],
            children: vec![],
            closing_tag: ElementClosingTag::Present,
            name: b"a".to_vec().into(),
            namespace: Namespace::Html,
            next_sibling_element_name: EMPTY,
        }
    );
}
