# rustfmt-json

Fast JSON formatter, validator, and minifier written in Rust.

## Install

```bash
cargo install --git https://github.com/abirkhan3323-source/rustfmt-json
```

## Usage

```bash
# Pretty-print
rustfmt-json data.json

# Validate only
rustfmt-json --validate data.json

# Minify
rustfmt-json --minify data.json > data.min.json

# Pipe from stdin
cat data.json | rustfmt-json
```

## Options

| Flag | Description |
|------|-------------|
| `-m, --minify` | Output minified JSON |
| `-v, --validate` | Print a validation result instead of formatted JSON |
| `-h, --help` | Show help |

## Using the library

To try the library from a checkout, run `cargo test --doc` for executable
examples or `cargo doc --no-deps --open` for the API reference.

To use it in another Rust project, add the dependency there:

```sh
cargo add --git https://github.com/abirkhan3323-source/rustfmt-json rustfmt-json
```

The package name has a hyphen, but Rust imports use an underscore:

```rust
use rustfmt_json::{minify, validate};

fn main() {
    let input = r#"{ "city": "New York" }"#;
    assert_eq!(minify(input).unwrap(), r#"{"city":"New York"}"#);
    assert!(validate("[1,]").is_err());
}
```

Use `get` with a parsed `serde_json::Value` for lookups. Sorting keys,
looking up paths and rendering basic YAML are library functions, not CLI flags.

## CLI examples

```bash
echo '{"a":1}' | rustfmt-json
rustfmt-json --validate file.json
```
