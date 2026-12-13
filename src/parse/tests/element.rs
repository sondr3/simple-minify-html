use crate::{
    ast::{AttrVal, Attributes, EMPTY, ElementClosingTag, NodeData},
    parse::{Parser, tokens::Token},
    spec::tag::{EMPTY_SLICE, ns::Namespace},
};

fn val(v: &[u8]) -> AttrVal {
    AttrVal {
        value: v.to_vec().into(),
        quote: None,
    }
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
            attributes: {
                let mut map = Attributes::new();
                map.push((b"type".to_vec().into(), val(b"password")));
                map.push((b"\"a\"".to_vec().into(), val(b"  b  ")));
                map.push((b":cd".to_vec().into(), val(b"")));
                map.push((b"e".to_vec().into(), val(b"")));
                map.push((b"=fg".to_vec().into(), val(b"/\\h")));
                map.push((b"i".to_vec().into(), val(b"")));
                map.push((b"j".to_vec().into(), val(b"")));
                map.push((b"k".to_vec().into(), val(b"")));
                map.push((b"l".to_vec().into(), val(b"")));
                map.push((b"m".to_vec().into(), val(b"n=o")));
                map.push((b"q".to_vec().into(), val(b"=\\r/s/")));
                map.push((b"t]".to_vec().into(), val(b"/u")));
                map.push((b"w".to_vec().into(), val(b"//")));
                map
            },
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
            attributes: {
                let mut map = Attributes::new();
                map.push((b"b".to_vec().into(), val(br#"\"c\""#)));
                map
            },
            children: vec![],
            closing_tag: ElementClosingTag::Present,
            name: b"a".to_vec().into(),
            namespace: Namespace::Html,
            next_sibling_element_name: EMPTY,
        }
    );
}
