//! Format, validate and query JSON in memory. Start with [`validate`]
//! to check syntax, or call [`pretty_print`] or [`minify`] directly
//! to parse and format in one step.

use serde_json::{Map, Value};
use std::io::{self, Read, Write};

/// Format a JSON value with two-space indentation.
///
/// Returns the parse error if the input is not a single JSON value.
///
/// ```
/// let pretty = rustfmt_json::pretty_print(r#"{"n":1}"#).unwrap();
/// assert_eq!(pretty, "{\n  \"n\": 1\n}");
/// ```
pub fn pretty_print(input: &str) -> Result<String, serde_json::Error> {
    let value: Value = serde_json::from_str(input)?;
    Ok(serde_json::to_string_pretty(&value).unwrap_or_default())
}

/// Parse JSON and serialize it without indentation or extra separators.
///
/// Spaces inside strings are data, not formatting. Invalid JSON returns an error.
///
/// ```
/// let compact = rustfmt_json::minify(r#"{ "name": "Ada Lovelace" }"#).unwrap();
/// assert_eq!(compact, r#"{"name":"Ada Lovelace"}"#);
/// ```
pub fn minify(input: &str) -> Result<String, serde_json::Error> {
    let value: Value = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&value).unwrap_or_default())
}

/// Check the syntax of one JSON value without returning the parsed tree.
///
/// This does not check the value against a schema. On error, inspect the
/// line and column reported by the parser.
///
/// ```
/// assert!(rustfmt_json::validate("null").is_ok());
/// let error = rustfmt_json::validate("[1,]").unwrap_err();
/// assert_eq!(error.line(), 1);
/// ```
pub fn validate(input: &str) -> Result<(), serde_json::Error> {
    serde_json::from_str::<Value>(input).map(|_| ())
}

/// Pretty-print JSON with recursively sorted object keys.
///
/// Array order is preserved, including when the elements are objects.
/// Invalid input returns a parse error.
///
/// ```
/// use rustfmt_json::{minify, sort_keys};
///
/// let sorted = sort_keys(r#"[{"z":0,"a":1},2,1]"#).unwrap();
/// assert_eq!(minify(&sorted).unwrap(), r#"[{"a":1,"z":0},2,1]"#);
/// ```
pub fn sort_keys(input: &str) -> Result<String, serde_json::Error> {
    let value: Value = serde_json::from_str(input)?;
    let sorted = sort_value(value);
    Ok(serde_json::to_string_pretty(&sorted).unwrap_or_default())
}

fn sort_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let sorted_map: Map<String, Value> = entries
                .into_iter()
                .map(|(k, v)| (k, sort_value(v)))
                .collect();
            Value::Object(sorted_map)
        }
        Value::Array(arr) => {
            Value::Array(arr.into_iter().map(sort_value).collect())
        }
        other => other,
    }
}

/// Borrow a nested value using a dot-separated path.
///
/// Each component names an object key or a zero-based array index. There
/// is no escape for a dot in a key. An absent key, invalid index or attempt
/// to descend into a scalar returns `None`; a JSON null is still a value.
///
/// ```
/// use serde_json::{json, Value};
///
/// let doc = json!({"rows": [{"id": null}]});
/// assert_eq!(rustfmt_json::get("rows.0.id", &doc), Some(&Value::Null));
/// assert_eq!(rustfmt_json::get("rows.1.id", &doc), None);
/// ```
pub fn get<'a>(path: &str, value: &'a Value) -> Option<&'a Value> {
    let mut current = value;
    for key in path.split('.') {
        match current {
            Value::Object(map) => current = map.get(key)?,
            Value::Array(arr) => {
                let idx: usize = key.parse().ok()?;
                current = arr.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// Render JSON as basic YAML-like text for display.
///
/// This is not a general YAML serializer: quoting and indentation are
/// limited, so do not rely on round-tripping arbitrary JSON. Invalid JSON
/// returns the parser's message as a string.
///
/// ```
/// assert_eq!(rustfmt_json::to_yaml("[1, true]").unwrap(), "- 1\n- true\n");
/// assert!(rustfmt_json::to_yaml("[").is_err());
/// ```
pub fn to_yaml(input: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(input).map_err(|e| e.to_string())?;
    let mut output = String::new();
    value_to_yaml(&value, 0, &mut output);
    Ok(output)
}

fn value_to_yaml(value: &Value, indent: usize, output: &mut String) {
    let prefix = "  ".repeat(indent);
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                output.push_str(&format!("{}{}:\n", prefix, k));
                value_to_yaml(v, indent + 1, output);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                output.push_str(&format!("{}- ", prefix));
                if let Value::Object(_) = item {
                    output.push('\n');
                    value_to_yaml(item, indent + 1, output);
                } else if let Value::Array(_) = item {
                    output.push('\n');
                    value_to_yaml(item, indent + 1, output);
                } else {
                    output.push_str(&format_value(item));
                    output.push('\n');
                }
            }
        }
        other => {
            output.push_str(&format_value(other));
            output.push('\n');
        }
    }
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            if s.contains('\n') || s.contains('"') || s.contains(':') {
                format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                s.clone()
            }
        }
        Value::Array(_) | Value::Object(_) => String::new(),
    }
}

/// Read standard input to EOF and pass its contents to a transformation.
///
/// Returns 1 and prints a diagnostic on a read or transformation error.
/// On success it writes the returned text without adding a newline and
/// returns 0. Write errors are not reflected in the return code.
///
/// ```no_run
/// use rustfmt_json::{minify, process_stdin};
///
/// fn main() {
///     let code = process_stdin(|s| minify(s).map_err(|e| e.to_string()));
///     std::process::exit(code);
/// }
/// ```
pub fn process_stdin<F>(f: F) -> i32
where
    F: Fn(&str) -> Result<String, String>,
{
    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("Error: failed to read stdin");
        return 1;
    }
    match f(&input) {
        Ok(output) => {
            let _ = io::stdout().write_all(output.as_bytes());
            0
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_valid() {
        assert!(validate(r#"{"a": 1}"#).is_ok());
    }

    #[test]
    fn test_validate_invalid() {
        assert!(validate(r#"{"a": 1"#).is_err());
    }

    #[test]
    fn test_minify() {
        let input = r#"{
            "a": 1,
            "b": 2
        }"#;
        let result = minify(input).unwrap();
        assert!(!result.contains('\n'));
    }

    #[test]
    fn test_sort_keys() {
        let input = r#"{"b": 2, "a": 1}"#;
        let result = sort_keys(input).unwrap();
        assert!(result.find("\"a\"").unwrap() < result.find("\"b\"").unwrap());
    }

    #[test]
    fn test_get_nested() {
        let json: Value = serde_json::from_str(r#"{"a": {"b": [10, 20, 30]}}"#).unwrap();
        assert_eq!(get("a.b.1", &json).unwrap().as_i64().unwrap(), 20);
    }
}
