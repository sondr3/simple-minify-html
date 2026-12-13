use std::borrow::Cow;
use std::fmt::{Debug, Formatter};
use std::str::from_utf8;

use crate::spec::tag::ns::Namespace;

pub mod c14n;

/// What follows the opening tag of an element.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ElementKind {
	/// Content, up to the [`Event::End`] of the element.
	Open,
	/// Nothing, as the element was self closed, which only elements that aren't HTML can be.
	SelfClosing,
	/// Nothing, as the element never has content.
	Void,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[allow(clippy::upper_case_acronyms)]
pub enum ScriptOrStyleLang {
	CSS,
	Data,
	JS,
	// A data block holding JSON.
	Json,
	JSModule,
}

/// Bytes that borrow from the source unless they had to be changed.
pub type Bytes<'s> = Cow<'s, [u8]>;

pub const EMPTY: Bytes<'static> = Cow::Borrowed(&[]);

pub struct AttrVal<'s> {
	// For serialisation only, not used for equality or value.
	pub quote: Option<u8>,
	pub value: Bytes<'s>,
}

impl AttrVal<'_> {
	pub fn as_slice(&self) -> &[u8] {
		&self.value
	}
}

/// Attributes in source order, without duplicate names.
pub type Attributes<'s> = Vec<(Bytes<'s>, AttrVal<'s>)>;

pub fn get_attr<'a>(attributes: &'a [(Bytes, AttrVal)], name: &[u8]) -> Option<&'a AttrVal<'a>> {
	attributes.iter().find(|(n, _)| n.as_ref() == name).map(|(_, v)| v)
}

impl Debug for AttrVal<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str(from_utf8(&self.value).unwrap())
	}
}

impl PartialEq for AttrVal<'_> {
	fn eq(&self, other: &Self) -> bool {
		self.value == other.value
	}
}

impl Eq for AttrVal<'_> {}

#[derive(Eq, PartialEq, Debug, Copy, Clone)]
pub enum RcdataContentType {
	Textarea,
	Title,
}

/// A piece of the document, in the order of the source. Elements are not nested: what is between
/// an [`Event::Start`] that is open and the [`Event::End`] matching it is the content of the element.
#[derive(Eq, PartialEq, Debug)]
pub enum Event<'s> {
	Bang {
		code: Bytes<'s>,
		// If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
		ended: bool,
	},
	Comment {
		code: Bytes<'s>,
		// If the source unexpectedly ended before `-->`, we can't add it, as otherwise output could be longer than source.
		ended: bool,
	},
	Doctype {
		// If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
		ended: bool,
	},
	// The end of the innermost open element.
	End {
		// If the source doesn't have a closing tag, then we can't add one, as otherwise output could be longer than source.
		omitted: bool,
	},
	Instruction {
		// Everything between `<?` and `>`, including any trailing `?`.
		code: Bytes<'s>,
		ended: bool,
	},
	// <title> or <textarea> element contents.
	RcdataContent {
		typ: RcdataContentType,
		text: Bytes<'s>,
	},
	// Entities should not be decoded in ScriptOrStyleContent.
	ScriptOrStyleContent {
		code: Bytes<'s>,
		lang: ScriptOrStyleLang,
	},
	Start {
		attributes: Attributes<'s>,
		kind: ElementKind,
		name: Bytes<'s>,
		namespace: Namespace,
	},
	// Contiguous text is always a single event.
	Text {
		value: Bytes<'s>,
	},
}
