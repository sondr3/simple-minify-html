#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Namespace {
	Html,
	Svg,
}

impl Namespace {
	/// The namespace the children of the element `tag` in this namespace are in. `tag` must be
	/// lowercase.
	///
	/// `<svg>` switches to SVG, and the HTML integration points of SVG switch back to HTML.
	#[must_use]
	pub fn of_children(self, tag: &[u8]) -> Namespace {
		match (self, tag) {
			(_, b"svg") => Namespace::Svg,
			(Namespace::Svg, b"foreignobject" | b"desc" | b"title") => Namespace::Html,
			_ => self,
		}
	}
}
