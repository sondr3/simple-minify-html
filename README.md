<h1 align="center">simple-minify-html</h1>
<p align="center">
    <a href="https://github.com/sondr3/simple-minify-html/actions"><img alt="GitHub Actions Status" src="https://github.com/sondr3/simple-minify-html/workflows/pipeline/badge.svg" /></a>
    <a href="https://crates.io/crates/simple-minify-html"><img alt="Crates" src="https://img.shields.io/crates/v/simple-minify-html.svg" /></a>
    <a href="https://docs.rs/simple-minify-html"><img alt="Docs" src="https://docs.rs/simple-minify-html/badge.svg" /></a>
</p>

<p align="center">
    <b>A fast and simple HTML minifier for Rust that is fully spec compliant</b>
</p>

- **Simple**: `minify(code, None)` and you're done
- **Fast**: Minifies while parsing instead of building a tree of the document.
- **Spec compliant**: Spec compliant HTML parsing and minification, no unexpected broken output
- **JavaScript and CSS**: minify JS with [OXC](https://oxc.rs/) and CSS with [lightningcss](https://lightningcss.dev/).

<details>
<summary>Table of Contents</summary>
<br />

- [What and why](#what-and-why)
- [Installation](#installation)
- [Usage](#usage)
  - [Configuration](#configuration)
  - [JavaScript minification](#javascript-minification)
  - [CSS minification](#css-minification)
- [License](#license)

</details>

# What and why

This started out as a fork of [wilsonzlin][wilson]'s great [minify-html][fork] and has
since been mostly rewritten. If you need bindings for other languages, templating
syntax or more knobs to turn, you should use that instead.

The differences include, but are not limited to:

- No support for other platforms than Rust
- Uses [astral-html](https://github.com/astral-sh/astral-html) to tokenize HTML as the specification says
- Uses [OXC](https://oxc.rs/) for JavaScript minification instead of [minify-js](https://github.com/wilsonzlin/minify-js)
- Does not support templating syntax
- Fewer configuration options
- No options that might leave the output not spec compliant
- No build script or generated code

View the [changelog](./CHANGELOG.md) to see the latest updates.

# Installation

```toml
[dependencies]
simple-minify-html = "0.18.0"
```

The minimum supported Rust version is 1.97.

# Usage

Check out the [docs](https://docs.rs/simple-minify-html) for the whole API.

```rust
use simple_minify_html::{Config, minify, minify_str};

// Source as bytes, which fails if it isn't valid UTF-8.
let minified = minify(b"<p>  Hello, world!  </p>", None).unwrap();
assert_eq!(minified, b"<p>Hello, world!");

// Source that is already known to be UTF-8, which can't fail.
let mut config = Config::new();
config.keep_closing_tags = true;
let minified = minify_str("<p>  Hello, world!  </p>", Some(config));
assert_eq!(minified, b"<p>Hello, world!</p>");
```

**NOTE:** The source has to be UTF-8. Code in other encodings has to be converted
first, as minifying it as is would corrupt it.

## Configuration

Everything is off by default, see [`Config`](https://docs.rs/simple-minify-html/latest/simple_minify_html/struct.Config.html).

| Option                            | Effect                                                             |
| --------------------------------- | ------------------------------------------------------------------ |
| `keep_closing_tags`               | Do not omit closing tags when possible.                            |
| `keep_comments`                   | Keep all comments.                                                 |
| `keep_html_and_head_opening_tags` | Do not omit `<html>` and `<head>` opening tags without attributes. |
| `keep_input_type_text_attr`       | Keep the `type=text` attribute on `<input>` elements.              |
| `keep_ssi_comments`               | Keep SSI comments.                                                 |
| `remove_bangs`                    | Remove all bangs.                                                  |
| `remove_processing_instructions`  | Remove all processing instructions.                                |

## JavaScript minification

To enable minification of JavaScript, enable the `js` feature and this will
automatically be handled:

```toml
[dependencies]
simple-minify-html = { version = "0.18.0", features = ["js"] }
```

Classic scripts are minified as scripts and module scripts as modules. Scripts
that fail to parse are left untouched.

## CSS minification

To enable minification of CSS, enable the `css` feature and this will
automatically be handled:

```toml
[dependencies]
simple-minify-html = { version = "0.18.0", features = ["css"] }
```

# License

MIT.

[wilson]: https://github.com/wilsonzlin
[fork]: https://github.com/wilsonzlin/minify-html
