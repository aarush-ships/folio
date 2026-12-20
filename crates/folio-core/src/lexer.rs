//! Byte-level PDF lexer for literal strings, hex strings, names, arrays, and delimiters.

use crate::{FolioError, MAX_PAREN_DEPTH};

/// A decoded literal string along with its exact inner byte span in the source buffer
/// and a per-decoded-byte mapping to `(raw_start, raw_end)` spans in the original buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedLiteral {
    pub raw_start: usize,
    pub raw_end: usize,
    pub inner_start: usize,
    pub inner_end: usize,
    pub bytes: Vec<u8>,
    pub byte_spans: Vec<(usize, usize)>,
}

/// A decoded hexadecimal string `<...>` with exact raw span and per-byte raw nibble spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedHex {
    pub raw_start: usize,
    pub raw_end: usize,
    pub inner_start: usize,
    pub inner_end: usize,
    pub bytes: Vec<u8>,
    pub byte_spans: Vec<(usize, usize)>,
}

/// PDF 1.7 Section 7.2.2 whitespace bytes: NUL, HT, LF, FF, CR, SP.
pub fn is_pdf_whitespace(b: u8) -> bool {
    matches!(b, 0x00 | 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

/// PDF 1.7 Section 7.2.2 delimiter bytes.
pub fn is_pdf_delimiter(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

/// Skip PDF whitespace and `% ... \n` comments starting at `pos`.
pub fn skip_ws_and_comments(data: &[u8], mut pos: usize) -> usize {
    while pos < data.len() {
        let b = data[pos];
        if is_pdf_whitespace(b) {
            pos += 1;
        } else if b == b'%' {
            pos += 1;
            while pos < data.len() && data[pos] != b'\n' && data[pos] != b'\r' {
                pos += 1;
            }
        } else {
            break;
        }
    }
    pos
}

/// Read a PDF `/Name` token starting at `pos` (where `data[pos] == b'/'`).
/// Returns `(name_without_slash, next_pos)`.
pub fn read_pdf_name(data: &[u8], pos: usize) -> Option<(String, usize)> {
    if data.get(pos) != Some(&b'/') {
        return None;
    }
    let mut i = pos + 1;
    let mut name = Vec::new();
    while i < data.len() {
        let b = data[i];
        if is_pdf_whitespace(b) || is_pdf_delimiter(b) {
            break;
        }
        if b == b'#' && i + 2 < data.len() {
            if let (Some(hi), Some(lo)) = (hex_val(data[i + 1]), hex_val(data[i + 2])) {
                name.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        name.push(b);
        i += 1;
    }
    if name.is_empty() {
        return None;
    }
    Some((String::from_utf8_lossy(&name).into_owned(), i))
}

/// Parse a PDF literal string `(...)` starting at `start` (where `data[start] == b'('`).
pub fn parse_literal_string(
    data: &[u8],
    start: usize,
    base_offset: usize,
) -> Result<DecodedLiteral, FolioError> {
    if data.get(start) != Some(&b'(') {
        return Err(FolioError::MalformedObject {
            offset: base_offset + start,
            detail: "expected '(' at start of literal string",
        });
    }
    let mut i = start + 1;
    let mut depth: usize = 1;
    let mut bytes = Vec::new();
    let mut byte_spans = Vec::new();

    while i < data.len() {
        let b = data[i];
        if b == b'\\' {
            let (decoded, next_i) = decode_escape(data, i, base_offset)?;
            if let Some(val) = decoded {
                bytes.push(val);
                byte_spans.push((base_offset + i, base_offset + next_i));
            }
            i = next_i;
            continue;
        }
        if b == b'(' {
            depth += 1;
            if depth > MAX_PAREN_DEPTH {
                return Err(FolioError::MalformedObject {
                    offset: base_offset + i,
                    detail: "literal string parenthesis nesting exceeds limit",
                });
            }
            bytes.push(b);
            byte_spans.push((base_offset + i, base_offset + i + 1));
            i += 1;
            continue;
        }
        if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Ok(DecodedLiteral {
                    raw_start: base_offset + start,
                    raw_end: base_offset + i + 1,
                    inner_start: base_offset + start + 1,
                    inner_end: base_offset + i,
                    bytes,
                    byte_spans,
                });
            }
            bytes.push(b);
            byte_spans.push((base_offset + i, base_offset + i + 1));
            i += 1;
            continue;
        }
        bytes.push(b);
        byte_spans.push((base_offset + i, base_offset + i + 1));
        i += 1;
    }

    Err(FolioError::MalformedObject {
        offset: base_offset + start,
        detail: "unterminated literal string",
    })
}

fn decode_escape(
    data: &[u8],
    backslash_pos: usize,
    base_offset: usize,
) -> Result<(Option<u8>, usize), FolioError> {
    let Some(&esc) = data.get(backslash_pos + 1) else {
        return Err(FolioError::MalformedObject {
            offset: base_offset + backslash_pos,
            detail: "dangling backslash in literal string",
        });
    };
    let single = match esc {
        b'n' => Some(b'\n'),
        b'r' => Some(b'\r'),
        b't' => Some(b'\t'),
        b'b' => Some(0x08),
        b'f' => Some(0x0C),
        b'(' => Some(b'('),
        b')' => Some(b')'),
        b'\\' => Some(b'\\'),
        _ => None,
    };
    if let Some(ch) = single {
        return Ok((Some(ch), backslash_pos + 2));
    }
    if esc == b'\r' {
        let next = if data.get(backslash_pos + 2) == Some(&b'\n') {
            backslash_pos + 3
        } else {
            backslash_pos + 2
        };
        return Ok((None, next));
    }
    if esc == b'\n' {
        return Ok((None, backslash_pos + 2));
    }
    if (b'0'..=b'7').contains(&esc) {
        let (val, end) = decode_octal(data, backslash_pos + 1);
        return Ok((Some(val), end));
    }
    Ok((Some(esc), backslash_pos + 2))
}

fn decode_octal(data: &[u8], start: usize) -> (u8, usize) {
    let mut val: u16 = 0;
    let mut end = start;
    while end < data.len() && end < start + 3 && (b'0'..=b'7').contains(&data[end]) {
        val = (val * 8) + u16::from(data[end] - b'0');
        end += 1;
    }
    ((val & 0xFF) as u8, end)
}

/// Parse a PDF hexadecimal string `<...>` starting at `start` (not `<<`).
pub fn parse_hex_string(
    data: &[u8],
    start: usize,
    base_offset: usize,
) -> Result<DecodedHex, FolioError> {
    if data.get(start) != Some(&b'<') || data.get(start + 1) == Some(&b'<') {
        return Err(FolioError::MalformedObject {
            offset: base_offset + start,
            detail: "expected '<' at start of hex string",
        });
    }
    let mut i = start + 1;
    let mut nibbles: Vec<(u8, usize)> = Vec::new();
    while i < data.len() {
        let b = data[i];
        if b == b'>' {
            let (bytes, byte_spans) = pack_hex_nibbles(&nibbles, base_offset);
            return Ok(DecodedHex {
                raw_start: base_offset + start,
                raw_end: base_offset + i + 1,
                inner_start: base_offset + start + 1,
                inner_end: base_offset + i,
                bytes,
                byte_spans,
            });
        }
        if is_pdf_whitespace(b) {
            i += 1;
            continue;
        }
        let Some(v) = hex_val(b) else {
            return Err(FolioError::MalformedObject {
                offset: base_offset + i,
                detail: "invalid hex digit in hex string",
            });
        };
        nibbles.push((v, i));
        i += 1;
    }
    Err(FolioError::MalformedObject {
        offset: base_offset + start,
        detail: "unterminated hex string",
    })
}

fn pack_hex_nibbles(nibbles: &[(u8, usize)], base_offset: usize) -> (Vec<u8>, Vec<(usize, usize)>) {
    let mut bytes = Vec::with_capacity(nibbles.len().div_ceil(2));
    let mut spans = Vec::with_capacity(nibbles.len().div_ceil(2));
    let mut idx = 0;
    while idx < nibbles.len() {
        let (hi, hi_pos) = nibbles[idx];
        if idx + 1 < nibbles.len() {
            let (lo, lo_pos) = nibbles[idx + 1];
            bytes.push((hi << 4) | lo);
            spans.push((base_offset + hi_pos, base_offset + lo_pos + 1));
            idx += 2;
        } else {
            bytes.push(hi << 4);
            spans.push((base_offset + hi_pos, base_offset + hi_pos + 1));
            idx += 1;
        }
    }
    (bytes, spans)
}

/// Convert an ASCII hex digit to `0..=15`.
pub fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_string_decodes_escapes_and_octal() {
        let raw = br"(A\(B\)\103)";
        let lit = parse_literal_string(raw, 0, 100).unwrap();
        assert_eq!(lit.bytes, b"A(B)C");
        assert_eq!(lit.raw_start, 100);
        assert_eq!(lit.raw_end, 112);
        assert_eq!(lit.byte_spans[0], (101, 102));
        assert_eq!(lit.byte_spans[1], (102, 104));
        assert_eq!(lit.byte_spans[4], (107, 111));
    }

    #[test]
    fn literal_string_rejects_deep_nesting() {
        let mut bomb = vec![b'('; MAX_PAREN_DEPTH + 5];
        bomb.extend(vec![b')'; MAX_PAREN_DEPTH + 5]);
        let err = parse_literal_string(&bomb, 0, 0).unwrap_err();
        assert!(matches!(err, FolioError::MalformedObject { .. }));
    }

    #[test]
    fn hex_string_decodes_ascii_and_odd_nibble() {
        let raw = b"<536563726574>";
        let hex = parse_hex_string(raw, 0, 10).unwrap();
        assert_eq!(hex.bytes, b"Secret");
        assert_eq!(hex.raw_start, 10);
        assert_eq!(hex.raw_end, 24);
    }

    #[test]
    fn pdf_name_decodes_hash_escape() {
        let raw = b"/Flate#44ecode /Next";
        let (name, next) = read_pdf_name(raw, 0).unwrap();
        assert_eq!(name, "FlateDecode");
        assert_eq!(next, 14);
    }
}
