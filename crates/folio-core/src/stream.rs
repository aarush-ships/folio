//! PDF stream boundary detection, `/Filter` fail-closed gate, and `Tj`/`TJ`/`'`/`"` extraction.

use crate::lexer::{
    is_pdf_delimiter, is_pdf_whitespace, parse_hex_string, parse_literal_string, read_pdf_name,
    skip_ws_and_comments,
};
use crate::parser::{decode_pdf_metadata_bytes, is_token_boundary};
use crate::{find_subslice, parse_ascii_int, FolioError};

/// A single decoded text operation (`Tj`, `TJ`, `'`, or `"`) with per-byte raw span tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextOp {
    pub is_tj_array: bool,
    pub is_hex_only: bool,
    pub decoded_bytes: Vec<u8>,
    pub decoded_text: String,
    /// For every byte in `decoded_bytes`, `(raw_start, raw_end, is_hex)` in the original PDF buffer.
    pub byte_sources: Vec<(usize, usize, bool)>,
}

/// A parsed PDF `stream ... endstream` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamBlock {
    pub dict_start: usize,
    pub dict_end: usize,
    pub data_start: usize,
    pub data_end: usize,
    pub is_metadata: bool,
    pub text_ops: Vec<TextOp>,
}

/// Locate all `stream ... endstream` blocks, enforce the fail-closed `/Filter` gate,
/// and extract all `Tj`/`TJ`/`'`/`"` text operations with exact byte mappings.
pub fn extract_stream_text_and_filters(bytes: &[u8]) -> Result<Vec<StreamBlock>, FolioError> {
    let mut blocks = Vec::new();
    let mut pos = 0;

    while pos < bytes.len() {
        let Some(rel) = find_subslice(&bytes[pos..], b"stream") else {
            break;
        };
        let kw_pos = pos + rel;
        if !is_stream_keyword(bytes, kw_pos) {
            pos = kw_pos + 6;
            continue;
        }
        let (dict_start, dict_end) = find_enclosing_dict(bytes, kw_pos).ok_or(
            FolioError::MalformedObject {
                offset: kw_pos,
                detail: "stream missing enclosing dictionary '<< ... >>'",
            },
        )?;
        let dict_slice = &bytes[dict_start..dict_end];
        check_stream_filters(dict_slice)?;

        let data_start = stream_data_start(bytes, kw_pos)?;
        let data_end = find_stream_end(bytes, data_start, dict_slice, kw_pos)?;
        let is_metadata = is_metadata_stream_dict(dict_slice);
        let text_ops = if is_metadata {
            Vec::new()
        } else {
            parse_content_text_ops(&bytes[data_start..data_end], data_start)?
        };
        blocks.push(StreamBlock {
            dict_start,
            dict_end,
            data_start,
            data_end,
            is_metadata,
            text_ops,
        });
        pos = data_end + b"endstream".len();
    }

    Ok(blocks)
}

/// Locate `endstream` using `/Length` when direct & valid, otherwise using a lexer-aware scan
/// that ignores `endstream` occurring inside `(...)` literal strings or `%` comments.
fn find_stream_end(
    bytes: &[u8],
    data_start: usize,
    dict_slice: &[u8],
    kw_pos: usize,
) -> Result<usize, FolioError> {
    if let Some(len) = extract_direct_length(dict_slice) {
        if let Some(candidate) = data_start.checked_add(len) {
            if candidate <= bytes.len() {
                let after_ws = skip_ws_and_comments(bytes, candidate);
                if bytes[after_ws..].starts_with(b"endstream")
                    && is_token_boundary(bytes, after_ws + 9)
                {
                    return Ok(candidate);
                }
            }
        }
    }
    find_endstream_lexer_aware(bytes, data_start).ok_or(FolioError::MalformedObject {
        offset: kw_pos,
        detail: "unterminated stream block (missing endstream)",
    })
}

fn extract_direct_length(dict_bytes: &[u8]) -> Option<usize> {
    let mut pos = 0;
    while pos < dict_bytes.len() {
        if dict_bytes[pos] != b'/' {
            pos += 1;
            continue;
        }
        let Some((name, next)) = read_pdf_name(dict_bytes, pos) else {
            pos += 1;
            continue;
        };
        if name != "Length" {
            pos = next;
            continue;
        }
        let vp = skip_ws_and_comments(dict_bytes, next);
        let mut end = vp;
        while end < dict_bytes.len() && dict_bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end == vp {
            return None;
        }
        let after = skip_ws_and_comments(dict_bytes, end);
        // Reject indirect object reference like `10 0 R`
        if dict_bytes.get(after).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let val = parse_ascii_int(&dict_bytes[vp..end])?;
        return usize::try_from(val).ok();
    }
    None
}

fn find_endstream_lexer_aware(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => {
                if let Ok(lit) = parse_literal_string(bytes, i, 0) {
                    i = lit.raw_end;
                    continue;
                }
                i += 1;
            }
            b'%' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'e' if bytes[i..].starts_with(b"endstream")
                && (i == start || is_token_boundary(bytes, i - 1))
                && is_token_boundary(bytes, i + 9) =>
            {
                return Some(i);
            }
            _ => {
                i += 1;
            }
        }
    }
    None
}

fn is_metadata_stream_dict(dict_bytes: &[u8]) -> bool {
    let mut pos = 0;
    while pos < dict_bytes.len() {
        if dict_bytes[pos] != b'/' {
            pos += 1;
            continue;
        }
        let Some((name, next)) = read_pdf_name(dict_bytes, pos) else {
            pos += 1;
            continue;
        };
        if name == "Type" || name == "Subtype" {
            let vp = skip_ws_and_comments(dict_bytes, next);
            if let Some((val, after)) = read_pdf_name(dict_bytes, vp) {
                if (name == "Type" && val == "Metadata") || (name == "Subtype" && val == "XML") {
                    return true;
                }
                pos = after;
                continue;
            }
        }
        pos = next;
    }
    false
}

fn is_stream_keyword(bytes: &[u8], kw_pos: usize) -> bool {
    if kw_pos >= 3 && &bytes[kw_pos - 3..kw_pos] == b"end" {
        return false;
    }
    let before_ok = kw_pos == 0 || is_token_boundary(bytes, kw_pos - 1);
    let after = bytes.get(kw_pos + 6).copied();
    let after_ok = matches!(after, Some(b'\n' | b'\r'));
    before_ok && after_ok
}

fn stream_data_start(bytes: &[u8], kw_pos: usize) -> Result<usize, FolioError> {
    let after = kw_pos + 6;
    if bytes.get(after) == Some(&b'\r') && bytes.get(after + 1) == Some(&b'\n') {
        Ok(after + 2)
    } else if matches!(bytes.get(after), Some(b'\n' | b'\r')) {
        Ok(after + 1)
    } else {
        Err(FolioError::MalformedObject {
            offset: kw_pos,
            detail: "stream keyword must be followed by CR+LF or LF",
        })
    }
}

/// Locate the enclosing `<< ... >>` dictionary immediately preceding `stream`,
/// validating forward with string-aware parsing so `(<<)` inside a value cannot fool it.
fn find_enclosing_dict(bytes: &[u8], stream_kw_pos: usize) -> Option<(usize, usize)> {
    let mut end = stream_kw_pos;
    while end > 0 && is_pdf_whitespace(bytes[end - 1]) {
        end -= 1;
    }
    if end < 2 || &bytes[end - 2..end] != b">>" {
        return None;
    }
    let dict_end = end;
    let search_floor = dict_end.saturating_sub(65_536);
    let mut best = None;
    let mut i = dict_end.saturating_sub(2);
    while i >= search_floor {
        if bytes[i..].starts_with(b"<<") && dict_closes_at(bytes, i, dict_end) {
            best = Some((i, dict_end));
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    best
}

fn dict_closes_at(bytes: &[u8], start: usize, target_end: usize) -> bool {
    let mut i = start;
    let mut depth: usize = 0;
    while i < target_end {
        match bytes[i] {
            b'(' => match parse_literal_string(bytes, i, 0) {
                Ok(lit) => i = lit.raw_end,
                Err(_) => return false,
            },
            b'%' => {
                i += 1;
                while i < target_end && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'<' if bytes.get(i + 1) == Some(&b'<') => {
                depth += 1;
                i += 2;
            }
            b'>' if bytes.get(i + 1) == Some(&b'>') => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i == target_end;
                }
            }
            _ => i += 1,
        }
    }
    false
}

/// Fail closed if any `/Filter` (single name or array of names) is present in the stream dict.
fn check_stream_filters(dict_bytes: &[u8]) -> Result<(), FolioError> {
    let mut pos = 0;
    while pos < dict_bytes.len() {
        if dict_bytes[pos] == b'(' {
            if let Ok(lit) = parse_literal_string(dict_bytes, pos, 0) {
                pos = lit.raw_end;
                continue;
            }
        }
        if dict_bytes[pos] != b'/' {
            pos += 1;
            continue;
        }
        let Some((name, next)) = read_pdf_name(dict_bytes, pos) else {
            pos += 1;
            continue;
        };
        if name != "Filter" {
            pos = next;
            continue;
        }
        let val_pos = skip_ws_and_comments(dict_bytes, next);
        if dict_bytes.get(val_pos) == Some(&b'/') {
            if let Some((filter, _)) = read_pdf_name(dict_bytes, val_pos) {
                return Err(FolioError::UnsupportedFilter { filter });
            }
        }
        if dict_bytes.get(val_pos) == Some(&b'[') {
            let filter = read_first_array_filter(dict_bytes, val_pos + 1);
            return Err(FolioError::UnsupportedFilter { filter });
        }
        return Err(FolioError::UnsupportedFilter {
            filter: "UnknownFilter".to_string(),
        });
    }
    Ok(())
}

fn read_first_array_filter(dict_bytes: &[u8], start: usize) -> String {
    let pos = skip_ws_and_comments(dict_bytes, start);
    if let Some((name, _)) = read_pdf_name(dict_bytes, pos) {
        return name;
    }
    "UnknownArrayFilter".to_string()
}

/// Parse `Tj`, `TJ`, `'`, and `"` text operators inside an uncompressed content stream.
pub fn parse_content_text_ops(
    stream_data: &[u8],
    base_offset: usize,
) -> Result<Vec<TextOp>, FolioError> {
    let mut ops = Vec::new();
    let mut pos = 0;

    while pos < stream_data.len() {
        pos = skip_ws_and_comments(stream_data, pos);
        if pos >= stream_data.len() {
            break;
        }
        match stream_data[pos] {
            b'(' => {
                let lit = parse_literal_string(stream_data, pos, base_offset)?;
                let next = skip_ws_and_comments(stream_data, lit.raw_end - base_offset);
                if let Some(op_len) = match_single_text_op(stream_data, next) {
                    let sources = lit
                        .byte_spans
                        .iter()
                        .map(|&(s, e)| (s, e, false))
                        .collect();
                    let decoded_text = decode_pdf_metadata_bytes(&lit.bytes);
                    ops.push(TextOp {
                        is_tj_array: false,
                        is_hex_only: false,
                        decoded_bytes: lit.bytes,
                        decoded_text,
                        byte_sources: sources,
                    });
                    pos = next + op_len;
                } else {
                    pos = lit.raw_end - base_offset;
                }
            }
            b'<' if stream_data.get(pos + 1) != Some(&b'<') => {
                let hex = parse_hex_string(stream_data, pos, base_offset)?;
                let next = skip_ws_and_comments(stream_data, hex.raw_end - base_offset);
                if let Some(op_len) = match_single_text_op(stream_data, next) {
                    let sources = hex
                        .byte_spans
                        .iter()
                        .map(|&(s, e)| (s, e, true))
                        .collect();
                    let decoded_text = decode_pdf_metadata_bytes(&hex.bytes);
                    ops.push(TextOp {
                        is_tj_array: false,
                        is_hex_only: true,
                        decoded_bytes: hex.bytes,
                        decoded_text,
                        byte_sources: sources,
                    });
                    pos = next + op_len;
                } else {
                    pos = hex.raw_end - base_offset;
                }
            }
            b'[' => {
                let (maybe_op, next_pos) = parse_tj_array(stream_data, pos, base_offset)?;
                if let Some(op) = maybe_op {
                    ops.push(op);
                }
                pos = next_pos;
            }
            _ => {
                pos = advance_token(stream_data, pos);
            }
        }
    }

    Ok(ops)
}

fn match_single_text_op(data: &[u8], pos: usize) -> Option<usize> {
    if matches_operator(data, pos, b"Tj") {
        Some(2)
    } else if matches_operator(data, pos, b"'") || matches_operator(data, pos, b"\"") {
        Some(1)
    } else {
        None
    }
}

fn parse_tj_array(
    stream_data: &[u8],
    start: usize,
    base_offset: usize,
) -> Result<(Option<TextOp>, usize), FolioError> {
    let mut i = start + 1;
    let mut decoded_bytes = Vec::new();
    let mut byte_sources = Vec::new();
    let mut has_literal = false;
    let mut has_hex = false;

    while i < stream_data.len() {
        i = skip_ws_and_comments(stream_data, i);
        if i >= stream_data.len() {
            break;
        }
        match stream_data[i] {
            b']' => {
                let after_bracket = skip_ws_and_comments(stream_data, i + 1);
                if matches_operator(stream_data, after_bracket, b"TJ") {
                    let decoded_text = decode_pdf_metadata_bytes(&decoded_bytes);
                    let op = TextOp {
                        is_tj_array: true,
                        is_hex_only: has_hex && !has_literal,
                        decoded_bytes,
                        decoded_text,
                        byte_sources,
                    };
                    return Ok((Some(op), after_bracket + 2));
                }
                return Ok((None, i + 1));
            }
            b'(' => {
                let lit = parse_literal_string(stream_data, i, base_offset)?;
                has_literal = true;
                decoded_bytes.extend_from_slice(&lit.bytes);
                byte_sources.extend(lit.byte_spans.iter().map(|&(s, e)| (s, e, false)));
                i = lit.raw_end - base_offset;
            }
            b'<' if stream_data.get(i + 1) != Some(&b'<') => {
                let hex = parse_hex_string(stream_data, i, base_offset)?;
                has_hex = true;
                decoded_bytes.extend_from_slice(&hex.bytes);
                byte_sources.extend(hex.byte_spans.iter().map(|&(s, e)| (s, e, true)));
                i = hex.raw_end - base_offset;
            }
            _ => {
                i = advance_token(stream_data, i);
            }
        }
    }
    Ok((None, stream_data.len()))
}

fn matches_operator(data: &[u8], pos: usize, op: &[u8]) -> bool {
    if pos + op.len() > data.len() {
        return false;
    }
    if &data[pos..pos + op.len()] != op {
        return false;
    }
    is_token_boundary(data, pos + op.len())
}

fn advance_token(data: &[u8], mut pos: usize) -> usize {
    if pos >= data.len() {
        return pos;
    }
    if is_pdf_delimiter(data[pos]) {
        return pos + 1;
    }
    while pos < data.len() && !is_pdf_whitespace(data[pos]) && !is_pdf_delimiter(data[pos]) {
        pos += 1;
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_flatedecode_even_with_decoy_dict_string() {
        let decoy = b"<< /Length 4 /Filter /FlateDecode /Note (<<) >>\nstream\nabcd\nendstream";
        assert!(matches!(
            extract_stream_text_and_filters(decoy),
            Err(FolioError::UnsupportedFilter { filter }) if filter == "FlateDecode"
        ));
    }

    #[test]
    fn ignores_endstream_inside_literal_string() {
        let body = b"BT (foo endstream bar) Tj (Secret) \" ET";
        let pdf = format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            body.len(),
            std::str::from_utf8(body).unwrap()
        );
        let blocks = extract_stream_text_and_filters(pdf.as_bytes()).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].text_ops.len(), 2);
        assert_eq!(blocks[0].text_ops[1].decoded_text, "Secret");
    }

    #[test]
    fn skips_xml_metadata_stream_from_tj_parsing() {
        let meta = b"<< /Type /Metadata /Subtype /XML /Length 22 >>\nstream\n<?xpacket begin=''?>\nendstream";
        let blocks = extract_stream_text_and_filters(meta).unwrap();
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].is_metadata);
        assert!(blocks[0].text_ops.is_empty());
    }
}
