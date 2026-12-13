use std::borrow::Cow;

use memchr::{memchr2, memchr3};

/// The only named character references that are shorter than the UTF-8 encoding of the characters
/// they represent.
const SHORTER_ENCODED_ENTITIES: [(&str, &str); 2] = [("\u{226B}\u{20D2}", "&nGt;"), ("\u{226A}\u{20D2}", "&nLt;")];

/// What the UTF-8 encoding of all of them starts with.
const SHORTER_ENCODED_FIRST_BYTE: u8 = 0xE2;

/// Longer than the longest named character reference, `&CounterClockwiseContourIntegral;`.
const MAX_NAME_LEN: usize = 40;

/// Whether `code`, which must start with an ampersand, would be decoded as a character reference.
fn starts_with_character_reference(code: &[u8], in_attr_val: bool) -> bool {
	debug_assert_eq!(code.first(), Some(&b'&'));
	match code.get(1) {
		Some(b'#') => match code.get(2) {
			Some(b'x' | b'X') => code.get(3).is_some_and(u8::is_ascii_hexdigit),
			Some(c) => c.is_ascii_digit(),
			None => false,
		},
		Some(c) if c.is_ascii_alphabetic() => {
			// Only the name and the character following it decide whether this is a reference,
			// so that is all the decoder needs to see.
			let mut end = 1 + code[1..].iter().take(MAX_NAME_LEN).take_while(|c| c.is_ascii_alphanumeric()).count();
			if matches!(code.get(end), Some(b';' | b'=')) {
				end += 1;
			}
			let candidate = std::str::from_utf8(&code[..end]).expect("candidate is ASCII");
			matches!(astral_html::decode(candidate, in_attr_val), Cow::Owned(_))
		}
		_ => false,
	}
}

/// Writes `code` to `out`, encoding ampersands when necessary, as well as UTF-8 sequences that are
/// shorter encoded and, if `encode_lt` is set, every `<`.
///
/// Does not handle the escaping of quotes and whitespace in attribute values.
pub fn write_encoded(out: &mut Vec<u8>, mut code: &[u8], in_attr_val: bool, encode_lt: bool) {
	// Searching for `&` twice is the same as not searching for `<`.
	let lt = if encode_lt { b'<' } else { b'&' };
	while let Some(pos) = memchr3(b'&', lt, SHORTER_ENCODED_FIRST_BYTE, code) {
		out.extend_from_slice(&code[..pos]);
		code = &code[pos..];
		let consumed = match code[0] {
			// A named entity inside an attribute value that doesn't end with semicolon but is
			// followed by an alphanumeric or `=` character is not decoded, so we don't need to
			// encode. The decoder takes care of that.
			// https://html.spec.whatwg.org/multipage/parsing.html#named-character-reference-state.
			b'&' if starts_with_character_reference(code, in_attr_val) => {
				out.extend_from_slice(b"&amp;");
				1
			}
			b'<' if encode_lt => {
				out.extend_from_slice(b"&lt;");
				1
			}
			SHORTER_ENCODED_FIRST_BYTE => {
				match SHORTER_ENCODED_ENTITIES.iter().find(|(decoded, _)| code.starts_with(decoded.as_bytes())) {
					Some((decoded, encoded)) => {
						out.extend_from_slice(encoded.as_bytes());
						decoded.len()
					}
					None => {
						out.push(SHORTER_ENCODED_FIRST_BYTE);
						1
					}
				}
			}
			c => {
				out.push(c);
				1
			}
		};
		code = &code[consumed..];
	}
	out.extend_from_slice(code);
}

/// Whether [`write_encoded`] could write something else than `code` when `<` is left as is.
pub fn may_need_encoding(code: &[u8]) -> bool {
	memchr2(b'&', SHORTER_ENCODED_FIRST_BYTE, code).is_some()
}

// Encodes ampersands when necessary, as well as UTF-8 sequences that are shorter encoded.
// Does not handle context-specific escaping e.g. `>`, `'`, `"`.
pub fn encode_entities(code: &[u8], in_attr_val: bool) -> Vec<u8> {
	let mut res = Vec::<u8>::with_capacity(code.len());
	write_encoded(&mut res, code, in_attr_val, false);
	res
}
