pub mod attr;
pub mod bang;
pub mod comment;
pub mod content;
pub mod css;
pub mod doctype;
pub mod element;
pub mod instruction;
pub mod js;
pub mod rcdata;
#[cfg(test)]
mod tests;

use crate::config::Config;

/// What minification needs to know beyond the node at hand.
pub struct Ctx<'a> {
	pub config: &'a Config,
	/// Whether the document may have a `<base>` element, which can change what a missing `target`
	/// attribute means.
	pub has_base: bool,
}

impl<'a> Ctx<'a> {
	pub fn new(config: &'a Config, src: &[u8]) -> Self {
		let has_base = memchr::memchr_iter(b'<', src)
			.any(|i| src.get(i + 1..i + 5).is_some_and(|n| n.eq_ignore_ascii_case(b"base")));
		Ctx { config, has_base }
	}
}
