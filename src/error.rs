use std::fmt::{Display, Formatter};
use std::str::Utf8Error;

/// Why the source code could not be minified.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
	/// The source code is not valid UTF-8. Code in other encodings has to be converted first, as
	/// minifying it as is would corrupt it.
	InvalidUtf8(Utf8Error),
}

impl Display for Error {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		match self {
			Error::InvalidUtf8(err) => write!(f, "source code is not valid UTF-8: {err}"),
		}
	}
}

impl std::error::Error for Error {
	fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
		match self {
			Error::InvalidUtf8(err) => Some(err),
		}
	}
}

impl From<Utf8Error> for Error {
	fn from(err: Utf8Error) -> Self {
		Error::InvalidUtf8(err)
	}
}

impl From<Error> for std::io::Error {
	fn from(err: Error) -> Self {
		std::io::Error::new(std::io::ErrorKind::InvalidData, err)
	}
}
