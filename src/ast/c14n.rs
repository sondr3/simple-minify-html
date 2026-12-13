use std::io::Write;
use std::sync::LazyLock;

use aho_corasick::{AhoCorasickBuilder, AhoCorasickKind, MatchKind};

use crate::ast::{ElementKind, Event};
use crate::parse::Parser;
use crate::pattern::Replacer;

static TEXT_REPLACER: LazyLock<Replacer> = LazyLock::new(|| {
	Replacer::new(
		AhoCorasickBuilder::new()
			.kind(Some(AhoCorasickKind::DFA))
			.match_kind(MatchKind::LeftmostLongest)
			.build(vec![b"&".to_vec(), b"<".to_vec()])
			.unwrap(),
		vec![b"&amp;".to_vec(), b"&lt;".to_vec()],
	)
});
static DOUBLE_QUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(|| {
	Replacer::new(
		AhoCorasickBuilder::new()
			.kind(Some(AhoCorasickKind::DFA))
			.match_kind(MatchKind::LeftmostLongest)
			.build(vec![b"&".to_vec(), b"\"".to_vec()])
			.unwrap(),
		vec![b"&amp;".to_vec(), b"&#34;".to_vec()],
	)
});
static SINGLE_QUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(|| {
	Replacer::new(
		AhoCorasickBuilder::new()
			.kind(Some(AhoCorasickKind::DFA))
			.match_kind(MatchKind::LeftmostLongest)
			.build(vec![b"&".to_vec(), b"'".to_vec()])
			.unwrap(),
		vec![b"&amp;".to_vec(), b"&#39;".to_vec()],
	)
});
static UNQUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(|| {
	Replacer::new(
		AhoCorasickBuilder::new()
			.kind(Some(AhoCorasickKind::DFA))
			.match_kind(MatchKind::LeftmostLongest)
			.build(vec![
				b"&".to_vec(),
				b">".to_vec(),
				b"\"".to_vec(),
				b"'".to_vec(),
				b"\x09".to_vec(),
				b"\x0a".to_vec(),
				b"\x0c".to_vec(),
				b"\x0d".to_vec(),
				b"\x20".to_vec(),
			])
			.unwrap(),
		vec![
			b"&amp;".to_vec(),
			b"&gt;".to_vec(),
			b"&#34;".to_vec(),
			b"&#39;".to_vec(),
			b"&#9;".to_vec(),
			b"&#10;".to_vec(),
			b"&#12;".to_vec(),
			b"&#13;".to_vec(),
			b"&#32;".to_vec(),
		],
	)
});

/// Writes the document that `parser` reads in a canonical form.
pub fn c14n_serialise<T: Write>(out: &mut T, mut parser: Parser) -> std::io::Result<()> {
	// The names of the elements that are open, innermost last.
	let mut open = Vec::new();
	while let Some(event) = parser.next() {
		match event {
			Event::Bang { code, .. } => {
				out.write_all(b"<!")?;
				out.write_all(&code)?;
				out.write_all(b">")?;
			}
			Event::Comment { code, .. } => {
				out.write_all(b"<!--")?;
				out.write_all(&code)?;
				out.write_all(b"-->")?;
			}
			Event::Doctype { .. } => {
				out.write_all(b"<!DOCTYPE html")?;
				out.write_all(b">")?;
			}
			Event::Start { attributes, kind, name, .. } => {
				out.write_all(b"<")?;
				out.write_all(&name)?;
				let mut attrs_sorted = attributes.iter().collect::<Vec<_>>();
				attrs_sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
				for (name, value) in &attrs_sorted {
					out.write_all(b" ")?;
					out.write_all(name)?;
					if !value.value.is_empty() {
						out.write_all(b"=")?;
						match value.quote {
							Some(b'"') => {
								out.write_all(b"\"")?;
								out.write_all(&DOUBLE_QUOTED_REPLACER.replace_all(&value.value))?;
								out.write_all(b"\"")?;
							}
							Some(b'\'') => {
								out.write_all(b"'")?;
								out.write_all(&SINGLE_QUOTED_REPLACER.replace_all(&value.value))?;
								out.write_all(b"'")?;
							}
							None => {
								out.write_all(&UNQUOTED_REPLACER.replace_all(&value.value))?;
							}
							_ => unreachable!(),
						};
					};
				}
				if kind == ElementKind::SelfClosing {
					out.write_all(b" /")?;
				};
				out.write_all(b">")?;
				if kind == ElementKind::Open {
					open.push(name);
				};
			}
			Event::End { omitted } => {
				let name = open.pop().expect("only an open element ends");
				if !omitted {
					out.write_all(b"</")?;
					out.write_all(&name)?;
					out.write_all(b">")?;
				};
			}
			Event::Instruction { code, .. } => {
				out.write_all(b"<?")?;
				out.write_all(&code)?;
				out.write_all(b">")?;
			}
			Event::RcdataContent { typ: _, text } => {
				out.write_all(&TEXT_REPLACER.replace_all(&text))?;
			}
			Event::ScriptOrStyleContent { code, .. } => {
				out.write_all(&code)?;
			}
			Event::Text { value } => {
				out.write_all(&TEXT_REPLACER.replace_all(&value))?;
			}
		};
	}
	Ok(())
}
