use std::borrow::Cow;

use crate::ast::Bytes;

pub fn trimmed(val: &[u8]) -> &[u8] {
	let mut start = 0;
	while val.get(start).filter(|&&c| c.is_ascii_whitespace()).is_some() {
		start += 1;
	}

	let mut end = val.len();
	while end > start && val.get(end - 1).filter(|&&c| c.is_ascii_whitespace()).is_some() {
		end -= 1;
	}

	&val[start..end]
}

pub fn left_trim(val: &mut Bytes) {
	let mut len = 0;
	while val.get(len).filter(|&&c| c.is_ascii_whitespace()).is_some() {
		len += 1;
	}
	match val {
		Cow::Borrowed(v) => *v = &v[len..],
		Cow::Owned(v) => drop(v.drain(0..len)),
	}
}

pub fn right_trim(val: &mut Bytes) {
	let mut retain = val.len();
	while retain > 0 && val.get(retain - 1).filter(|&&c| c.is_ascii_whitespace()).is_some() {
		retain -= 1;
	}
	match val {
		Cow::Borrowed(v) => *v = &v[..retain],
		Cow::Owned(v) => v.truncate(retain),
	}
}

pub fn collapse_whitespace(val: &mut Bytes) {
	// Whether `c` is kept, as a space if it is whitespace. Runs of whitespace become a single space.
	fn keep(in_whitespace: &mut bool, c: &mut u8) -> bool {
		let was_in_whitespace = std::mem::replace(in_whitespace, c.is_ascii_whitespace());
		if *in_whitespace {
			*c = b' ';
		};
		!(*in_whitespace && was_in_whitespace)
	}

	// Only take ownership if there is something to collapse, which is any whitespace but a space on its own.
	let mut in_whitespace = false;
	let Some(first) = val.iter().position(|&c| {
		let was_in_whitespace = std::mem::replace(&mut in_whitespace, c.is_ascii_whitespace());
		in_whitespace && (was_in_whitespace || c != b' ')
	}) else {
		return;
	};

	let mut in_whitespace = false;
	match val {
		Cow::Owned(val) => val.retain_mut(|c| keep(&mut in_whitespace, c)),
		Cow::Borrowed(src) => {
			let (unchanged, rest) = src.split_at(first);
			let mut collapsed = Vec::with_capacity(src.len());
			collapsed.extend_from_slice(unchanged);
			in_whitespace = unchanged.last().is_some_and(u8::is_ascii_whitespace);
			collapsed.extend(rest.iter().copied().filter_map(|mut c| keep(&mut in_whitespace, &mut c).then_some(c)));
			*val = Cow::Owned(collapsed);
		}
	}
}

pub fn remove_all_whitespace(val: &mut Bytes) {
	if !val.iter().any(|&c| c.is_ascii_whitespace()) {
		return;
	}
	let val = val.to_mut();
	let mut write = 0;
	for i in 0..val.len() {
		let c = val[i];
		if c.is_ascii_whitespace() {
			// Skip this character.
			continue;
		};
		val[write] = c;
		write += 1;
	}
	val.truncate(write);
}

pub fn is_all_whitespace(val: &[u8]) -> bool {
	for &c in val {
		if !c.is_ascii_whitespace() {
			return false;
		};
	}
	true
}

/// Collapse whitespace in CSS, leaving strings as they are.
///
/// Nothing is done if the value has comments or escapes, as telling where strings start and end
/// is no longer simple then.
pub fn collapse_css_whitespace(val: &mut Bytes) {
	if !val.iter().any(u8::is_ascii_whitespace) || val.contains(&b'\\') || val.windows(2).any(|w| w == b"/*") {
		return;
	}
	let mut out = Vec::with_capacity(val.len());
	let mut quote = None;
	let mut in_whitespace = false;
	for &c in val.iter() {
		if let Some(q) = quote {
			// An unescaped newline ends a string too, even though it makes it a bad one.
			if c == q || matches!(c, b'\n' | b'\r' | b'\x0c') {
				quote = None;
			};
			out.push(c);
		} else if c.is_ascii_whitespace() {
			if !in_whitespace {
				out.push(b' ');
			};
			in_whitespace = true;
			continue;
		} else {
			if c == b'"' || c == b'\'' {
				quote = Some(c);
			};
			out.push(c);
		};
		in_whitespace = false;
	}
	if out != **val {
		*val = Cow::Owned(out);
	}
}
