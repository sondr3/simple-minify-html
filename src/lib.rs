#![deny(unsafe_code)]

use std::io::Write;

use crate::ast::c14n::c14n_serialise;
pub use crate::config::Config;
pub use crate::error::Error;
use crate::minify::Ctx;
use crate::minify::content::minify_content;
use crate::parse::Parser;

mod ast;
mod config;
mod entity;
mod error;
mod minify;
mod parse;
mod pattern;
mod spec;
mod tag;
#[cfg(test)]
mod tests;
mod whitespace;

/// Minifies UTF-8 HTML code, represented as an array of bytes.
///
/// # Arguments
///
/// * `code` - A slice of bytes representing the source code to minify.
/// * `config` - Configuration object to adjust minification approach.
///
/// # Examples
///
/// ```
/// use simple_minify_html::{Config, minify};
///
/// let mut code: &[u8] = b"<p>  Hello, world!  </p>";
/// let mut config = Config::new();
/// config.keep_comments = true;
/// let minified = minify(&code, Some(config)).unwrap();
/// assert_eq!(minified, b"<p>Hello, world!".to_vec());
/// ```
///
/// # Errors
///
/// Returns [`Error::InvalidUtf8`] if the source code is not valid UTF-8, as code in another encoding
/// can't be minified without corrupting it.
pub fn minify(src: &[u8], config: Option<Config>) -> Result<Vec<u8>, Error> {
	Ok(minify_str(std::str::from_utf8(src)?, config))
}

/// Minifies HTML code that is already known to be UTF-8, which saves checking that it is.
///
/// # Examples
///
/// ```
/// use simple_minify_html::minify_str;
///
/// assert_eq!(minify_str("<p>  Hello, world!  </p>", None), b"<p>Hello, world!");
/// ```
#[must_use]
pub fn minify_str(src: &str, config: Option<Config>) -> Vec<u8> {
	let mut out = Vec::with_capacity(src.len());
	let config = config.unwrap_or_default();
	let ctx = Ctx::new(&config, src.as_bytes());
	minify_content(&ctx, &mut out, Parser::new(src));
	out.shrink_to_fit();
	out
}

/// Writes UTF-8 HTML code in a canonical form.
///
/// # Errors
///
/// Returns an error if writing to `out` fails, or one of the kind
/// [`InvalidData`](std::io::ErrorKind::InvalidData) holding [`Error::InvalidUtf8`] if the source
/// code is not valid UTF-8.
pub fn canonicalize<T: Write>(out: &mut T, src: &[u8]) -> std::io::Result<()> {
	let src = std::str::from_utf8(src).map_err(Error::from)?;
	c14n_serialise(out, Parser::new(src))
}
