#[cfg(feature = "js")]
use oxc_allocator::Allocator;
#[cfg(feature = "js")]
use oxc_codegen::{Codegen, CodegenOptions};
#[cfg(feature = "js")]
use oxc_minifier::{Minifier, MinifierOptions};
#[cfg(feature = "js")]
use oxc_parser::Parser;
#[cfg(feature = "js")]
use oxc_span::SourceType;

use crate::whitespace::trimmed;

#[cfg(feature = "js")]
pub fn minify_js(out: &mut Vec<u8>, code: &[u8], module: bool) {
	let allocator = Allocator::default();
	// Classic scripts share their top-level scope with every other script on the page, so their
	// top-level bindings must be neither removed nor renamed; oxc only guarantees that for scripts.
	let source_type = if module { SourceType::mjs() } else { SourceType::script() };
	let minified = std::str::from_utf8(code).ok().and_then(|code| minify(&allocator, code, source_type));
	match minified {
		Some(minified) => out.extend_from_slice(trimmed(minified.as_bytes())),
		// Leave code we can't parse untouched rather than emitting a broken or empty program.
		None => out.extend_from_slice(trimmed(code)),
	}
}

#[cfg(feature = "js")]
fn minify(allocator: &Allocator, source: &str, source_type: SourceType) -> Option<String> {
	let ret = Parser::new(allocator, source, source_type).parse();
	if ret.fatal_error || ret.diagnostics.has_errors() {
		return None;
	}
	let mut program = ret.program;
	let ret = Minifier::new(MinifierOptions::default()).minify(allocator, &mut program);
	Some(Codegen::new().with_options(CodegenOptions::minify()).with_scoping(ret.scoping).build(&program).code)
}

#[cfg(not(feature = "js"))]
pub fn minify_js(out: &mut Vec<u8>, code: &[u8], _module: bool) {
	out.extend_from_slice(trimmed(code));
}
