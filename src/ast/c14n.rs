use std::io::Write;
use std::sync::LazyLock;

use aho_corasick::{AhoCorasickBuilder, AhoCorasickKind, MatchKind};

use crate::ast::{Bytes, ElementClosingTag, NodeData};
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

// What is left to write, last first.
enum Todo<'s> {
	Node(NodeData<'s>),
	ClosingTag(Bytes<'s>),
}

/// Writes `nodes` in a canonical form.
///
/// What is left to write is kept on a stack of our own instead of recursing, so that deeply
/// nested elements can't overflow the call stack.
pub fn c14n_serialise_ast<T: Write>(out: &mut T, nodes: Vec<NodeData>) -> std::io::Result<()> {
	let mut todo = nodes.into_iter().rev().map(Todo::Node).collect::<Vec<_>>();
	let res = c14n_serialise_todo(out, &mut todo);
	// Nodes that are left after an error could be nested too deeply to be dropped as they are.
	while let Some(left) = todo.pop() {
		if let Todo::Node(NodeData::Element { children, .. }) = left {
			todo.extend(children.into_iter().map(Todo::Node));
		};
	}
	res
}

fn c14n_serialise_todo<'s, T: Write>(out: &mut T, todo: &mut Vec<Todo<'s>>) -> std::io::Result<()> {
	while let Some(next) = todo.pop() {
		let node = match next {
			Todo::Node(node) => node,
			Todo::ClosingTag(name) => {
				out.write_all(b"</")?;
				out.write_all(&name)?;
				out.write_all(b">")?;
				continue;
			}
		};
		c14n_serialise_node(out, node, todo)?;
	}
	Ok(())
}

// Writes `node`, leaving its children and closing tag on `todo`.
fn c14n_serialise_node<'s, T: Write>(out: &mut T, node: NodeData<'s>, todo: &mut Vec<Todo<'s>>) -> std::io::Result<()> {
	match node {
		NodeData::Bang { code, .. } => {
			out.write_all(b"<!")?;
			out.write_all(&code)?;
			out.write_all(b">")?;
		}
		NodeData::Comment { code, .. } => {
			out.write_all(b"<!--")?;
			out.write_all(&code)?;
			out.write_all(b"-->")?;
		}
		NodeData::Doctype { .. } => {
			out.write_all(b"<!DOCTYPE html")?;
			out.write_all(b">")?;
		}
		NodeData::Element { attributes, closing_tag, children, name, .. } => {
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
			if closing_tag == ElementClosingTag::SelfClosing {
				out.write_all(b" /")?;
			};
			out.write_all(b">")?;
			// The closing tag is written once the children before it on the stack are.
			if closing_tag == ElementClosingTag::Present {
				todo.push(Todo::ClosingTag(name));
			};
			todo.extend(children.into_iter().rev().map(Todo::Node));
		}
		NodeData::Instruction { code, .. } => {
			out.write_all(b"<?")?;
			out.write_all(&code)?;
			out.write_all(b">")?;
		}
		NodeData::RcdataContent { typ: _, text } => {
			out.write_all(&TEXT_REPLACER.replace_all(&text))?;
		}
		NodeData::ScriptOrStyleContent { code, .. } => {
			out.write_all(&code)?;
		}
		NodeData::Text { value } => {
			out.write_all(&TEXT_REPLACER.replace_all(&value))?;
		}
	};
	Ok(())
}
