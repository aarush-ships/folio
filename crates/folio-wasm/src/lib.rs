//! `folio-wasm` — `wasm-bindgen` browser bridge for `folio-core`.
//! Zero external JSON dependencies: uses a strict, zero-panic RFC 8259 JSON string-array parser.

use folio_core::{audit_pdf, inspect_pdf, redact_pdf, RedactOptions};
use wasm_bindgen::prelude::*;

const MAX_PATTERNS_JSON_BYTES: usize = 64 * 1024;
const MAX_PATTERN_COUNT: usize = 256;

/// Inspect a PDF byte slice and return a JSON summary string.
#[wasm_bindgen]
pub fn inspect_pdf_json(bytes: &[u8]) -> Result<String, JsValue> {
    inspect_pdf(bytes)
        .map(|info| info.to_json())
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

/// Redact all patterns (passed as a JSON array of strings) from `bytes`,
/// failing closed on unsupported filters or surviving matches.
#[wasm_bindgen]
pub fn redact_pdf_bytes(
    bytes: &[u8],
    patterns_json: &str,
    case_insensitive: bool,
) -> Result<Vec<u8>, JsValue> {
    let patterns =
        parse_json_string_array(patterns_json).map_err(|msg| JsValue::from_str(&msg))?;
    let options = RedactOptions {
        case_insensitive,
        scrub_all_xmp: false,
    };
    redact_pdf(bytes, &patterns, options)
        .map(|res| res.redacted_bytes)
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

/// Audit a PDF byte slice for surviving occurrences of `patterns_json`.
#[wasm_bindgen]
pub fn audit_pdf_json(
    bytes: &[u8],
    patterns_json: &str,
    case_insensitive: bool,
) -> Result<String, JsValue> {
    let patterns =
        parse_json_string_array(patterns_json).map_err(|msg| JsValue::from_str(&msg))?;
    audit_pdf(bytes, &patterns, case_insensitive)
        .map(|rep| rep.to_json())
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

/// Strict, zero-panic RFC 8259 parser for a JSON array of strings (supporting UTF-16 surrogates).
fn parse_json_string_array(input: &str) -> Result<Vec<String>, String> {
    if input.len() > MAX_PATTERNS_JSON_BYTES {
        return Err("patterns_json exceeds 64 KiB safety limit".to_string());
    }
    let bytes = input.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if bytes.get(i) != Some(&b'[') {
        return Err("patterns_json must be a JSON array of strings".to_string());
    }
    i = skip_ws(bytes, i + 1);
    let mut out = Vec::new();
    if bytes.get(i) == Some(&b']') {
        if skip_ws(bytes, i + 1) != bytes.len() {
            return Err("trailing characters after JSON array".to_string());
        }
        return Ok(out);
    }

    loop {
        if out.len() >= MAX_PATTERN_COUNT {
            return Err("pattern count exceeds limit of 256".to_string());
        }
        let (s, next_i) = parse_json_string(input, i)?;
        out.push(s);
        i = skip_ws(bytes, next_i);
        match bytes.get(i) {
            Some(&b',') => i = skip_ws(bytes, i + 1),
            Some(&b']') => {
                if skip_ws(bytes, i + 1) != bytes.len() {
                    return Err("trailing characters after JSON array".to_string());
                }
                return Ok(out);
            }
            _ => return Err("expected ',' or ']' in patterns_json".to_string()),
        }
    }
}

fn parse_json_string(input: &str, start: usize) -> Result<(String, usize), String> {
    let bytes = input.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return Err("expected '\"' in patterns_json".to_string());
    }
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            return Ok((out, i + 1));
        }
        if b < 0x20 {
            return Err("unescaped control character in patterns_json".to_string());
        }
        if b == b'\\' {
            let (ch, next_i) = decode_json_escape(bytes, i)?;
            out.push(ch);
            i = next_i;
            continue;
        }
        let Some(ch) = input[i..].chars().next() else {
            return Err("invalid UTF-8 boundary in patterns_json".to_string());
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    Err("unterminated string in patterns_json".to_string())
}

fn parse_hex4(bytes: &[u8], start: usize) -> Result<u32, String> {
    let hex_slice = bytes
        .get(start..start + 4)
        .ok_or_else(|| "truncated \\u escape in patterns_json".to_string())?;
    let hex_str = std::str::from_utf8(hex_slice)
        .map_err(|_| "invalid \\u escape in patterns_json".to_string())?;
    u32::from_str_radix(hex_str, 16).map_err(|_| "invalid hex in \\u escape".to_string())
}

fn decode_json_escape(bytes: &[u8], backslash: usize) -> Result<(char, usize), String> {
    let Some(&esc) = bytes.get(backslash + 1) else {
        return Err("dangling escape in patterns_json".to_string());
    };
    let ch = match esc {
        b'"' => '"',
        b'\\' => '\\',
        b'/' => '/',
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'b' => '\u{0008}',
        b'f' => '\u{000C}',
        b'u' => {
            let code = parse_hex4(bytes, backslash + 2)?;
            if (0xD800..=0xDBFF).contains(&code) {
                if bytes.get(backslash + 6..backslash + 8) != Some(b"\\u") {
                    return Err("unpaired high surrogate in patterns_json".to_string());
                }
                let low = parse_hex4(bytes, backslash + 8)?;
                if !(0xDC00..=0xDFFF).contains(&low) {
                    return Err("invalid low surrogate in patterns_json".to_string());
                }
                let scalar = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                let c = char::from_u32(scalar)
                    .ok_or_else(|| "invalid unicode scalar".to_string())?;
                return Ok((c, backslash + 12));
            }
            let c = char::from_u32(code).ok_or_else(|| "invalid unicode scalar".to_string())?;
            return Ok((c, backslash + 6));
        }
        _ => return Err("unsupported escape sequence in patterns_json".to_string()),
    };
    Ok((ch, backslash + 2))
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_json_string_array_with_surrogates() {
        let parsed =
            parse_json_string_array("[\"SSN 123-45-6789\", \"a\\\"b\\nc\", \"\\uD83D\\uDE00\"]")
                .unwrap();
        assert_eq!(parsed, vec!["SSN 123-45-6789", "a\"b\nc", "\u{1F600}"]);
    }

    #[test]
    fn rejects_trailing_garbage_and_controls() {
        assert!(parse_json_string_array("[] trailing").is_err());
        assert!(parse_json_string_array("[\"a\nb\"]").is_err());
        assert!(parse_json_string_array("{\"a\":1}").is_err());
    }
}
