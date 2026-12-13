use crate::ast::{AttrVal, Bytes, get_attr};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Namespace {
	Html,
	MathMl,
	Svg,
}

impl Namespace {
	/// The namespace of the element `tag` when it is found in this namespace. `tag` must be
	/// lowercase.
	#[must_use]
	pub fn of_element(self, tag: &[u8]) -> Namespace {
		match tag {
			b"svg" => Namespace::Svg,
			b"math" => Namespace::MathMl,
			_ => self,
		}
	}

	/// The namespace the children of the element `tag` in this namespace are in. `tag` must be
	/// lowercase.
	///
	/// `<svg>` switches to SVG and `<math>` to MathML, and their HTML and text integration points
	/// switch back to HTML.
	#[must_use]
	pub fn of_children(self, tag: &[u8], attributes: &[(Bytes, AttrVal)]) -> Namespace {
		match (self, tag) {
			(_, b"svg") => Namespace::Svg,
			(_, b"math") => Namespace::MathMl,
			(Namespace::Svg, b"foreignobject" | b"desc" | b"title") => Namespace::Html,
			(Namespace::MathMl, b"mi" | b"mo" | b"mn" | b"ms" | b"mtext") => Namespace::Html,
			// Holds HTML only if it says so, and content MathML with elements like `<plus/>` otherwise.
			(Namespace::MathMl, b"annotation-xml")
				if get_attr(attributes, b"encoding").is_some_and(|encoding| {
					encoding.value.eq_ignore_ascii_case(b"text/html")
						|| encoding.value.eq_ignore_ascii_case(b"application/xhtml+xml")
				}) =>
			{
				Namespace::Html
			}
			_ => self,
		}
	}
}
