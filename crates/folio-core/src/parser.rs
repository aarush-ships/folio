//! Structural PDF parser: header validation, `startxref`/`%%EOF`, `/Encrypt` and `/ObjStm`
//! fail-closed gates, page counting, Info dictionary extraction, and XMP packet location.

use crate::lexer::{
    is_pdf_delimiter, is_pdf_whitespace, parse_hex_string, parse_literal_string, read_pdf_name,
    skip_ws_and_comments,
};
use crate::stream::{extract_stream_text_and_filters, StreamBlock};
use crate::{check_size_limit, escape_json_str, find_subslice, find_subslice_ci, FolioError};

/// Info dictionary keys inspected and scrubbed by Folio.
pub const INFO_KEYS: [&str; 6] = [
    "Title", "Author", "Subject", "Keywords", "Creator", "Producer",
];

/// A single metadata entry located inside a PDF Info dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoEntry {
    pub key: String,
    pub value: String,
    pub raw_start: usize,
    pub raw_end: usize,
    pub inner_start: usize,
    pub inner_end: usize,
    pub is_hex: bool,
}

/// Byte span of an embedded XMP metadata packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmpSpan {
    pub start: usize,
    pub end: usize,
}

/// Complete read-only inspection summary of a PDF document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfInspection {
    pub version: String,
    pub byte_len: usize,
    pub page_count: usize,
    pub stream_count: usize,
    pub startxref_offset: usize,
    pub has_xmp: bool,
    pub xmp_spans: Vec<XmpSpan>,
    pub info_entries: Vec<InfoEntry>,
    pub extracted_text: Vec<String>,
}

impl PdfInspection {
    /// Serialize inspection summary to deterministic JSON without external crates.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        out.push_str(&format!(
            "\"version\":\"{}\",",
            escape_json_str(&self.version)
        ));
        out.push_str(&format!("\"byte_len\":{},", self.byte_len));
        out.push_str(&format!("\"page_count\":{},", self.page_count));
        out.push_str(&format!("\"stream_count\":{},", self.stream_count));
        out.push_str(&format!("\"startxref_offset\":{},", self.startxref_offset));
        out.push_str(&format!("\"has_xmp\":{},", self.has_xmp));
        out.push_str(&format!("\"xmp_count\":{},", self.xmp_spans.len()));

        out.push_str("\"info\":[");
        for (i, entry) in self.info_entries.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"key\":\"{}\",\"value\":\"{}\",\"raw_start\":{},\"raw_end\":{}}}",
                escape_json_str(&entry.key),
                escape_json_str(&entry.value),
                entry.raw_start,
                entry.raw_end
            ));
        }
        out.push_str("],\"extracted_text\":[");
        for (i, line) in self.extracted_text.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(&escape_json_str(line));
            out.push('"');
        }
        out.push_str("]}");
        out
    }
}

/// Perform full structural validation and read-only inspection of a PDF buffer.
pub fn inspect_document(bytes: &[u8]) -> Result<PdfInspection, FolioError> {
    check_size_limit(bytes)?;
    let version = validate_header(bytes)?;
    let startxref_offset = validate_trailer_anchors(bytes)?;
    reject_encrypted_or_objstm(bytes)?;

    let streams = extract_stream_text_and_filters(bytes)?;
    let page_count = count_pages(bytes);
    let info_entries = find_info_entries(bytes)?;
    let xmp_spans = find_xmp_spans(bytes);
    let extracted_text = collect_text_lines(&streams);

    Ok(PdfInspection {
        version,
        byte_len: bytes.len(),
        page_count,
        stream_count: streams.len(),
        startxref_offset,
        has_xmp: !xmp_spans.is_empty(),
        xmp_spans,
        info_entries,
        extracted_text,
    })
}

/// Validate `%PDF-x.y` within the first 1024 bytes.
pub fn validate_header(bytes: &[u8]) -> Result<String, FolioError> {
    let window = &bytes[..bytes.len().min(1024)];
    let pos = find_subslice(window, b"%PDF-").ok_or(FolioError::InvalidHeader)?;
    let ver_start = pos + 5;
    if ver_start + 3 > window.len() {
        return Err(FolioError::InvalidHeader);
    }
    let major = window[ver_start];
    let dot = window[ver_start + 1];
    let minor = window[ver_start + 2];
    if !major.is_ascii_digit() || dot != b'.' || !minor.is_ascii_digit() {
        return Err(FolioError::InvalidHeader);
    }
    Ok(format!("{}.{}", major as char, minor as char))
}

/// Validate that both `startxref` and `%%EOF` are present in the document.
pub fn validate_trailer_anchors(bytes: &[u8]) -> Result<usize, FolioError> {
    let eof_pos = rfind_subslice(bytes, b"%%EOF").ok_or(FolioError::MissingStartXref)?;
    let startxref_pos =
        rfind_subslice(&bytes[..eof_pos], b"startxref").ok_or(FolioError::MissingStartXref)?;
    Ok(startxref_pos)
}

fn rfind_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).rposition(|w| w == needle)
}

/// Fail closed on `/Encrypt` dictionaries and PDF 1.5+ compressed `/ObjStm` object streams.
pub fn reject_encrypted_or_objstm(bytes: &[u8]) -> Result<(), FolioError> {
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] == b'/' {
            if let Some((name, next)) = read_pdf_name(bytes, pos) {
                if name == "Encrypt" {
                    return Err(FolioError::EncryptedDocument);
                }
                if name == "ObjStm" {
                    return Err(FolioError::UnsupportedFilter {
                        filter: "ObjStm".to_string(),
                    });
                }
                pos = next;
                continue;
            }
        }
        pos += 1;
    }
    Ok(())
}

/// Count `/Type /Page` objects while excluding `/Type /Pages` parent nodes.
pub fn count_pages(bytes: &[u8]) -> usize {
    let mut count = 0;
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] == b'/' {
            if let Some((name, next)) = read_pdf_name(bytes, pos) {
                if name == "Type" {
                    let after_ws = skip_ws_and_comments(bytes, next);
                    if let Some((type_val, after_val)) = read_pdf_name(bytes, after_ws) {
                        if type_val == "Page" {
                            count += 1;
                        }
                        pos = after_val;
                        continue;
                    }
                }
                pos = next;
                continue;
            }
        }
        pos += 1;
    }
    count
}

/// Locate all Info dictionary key/value entries (`/Title`, `/Author`, etc.).
pub fn find_info_entries(bytes: &[u8]) -> Result<Vec<InfoEntry>, FolioError> {
    let mut entries = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] != b'/' {
            pos += 1;
            continue;
        }
        let Some((name, next)) = read_pdf_name(bytes, pos) else {
            pos += 1;
            continue;
        };
        if !INFO_KEYS.contains(&name.as_str()) {
            pos = next;
            continue;
        }
        let val_pos = skip_ws_and_comments(bytes, next);
        match bytes.get(val_pos) {
            Some(&b'(') => {
                let lit = parse_literal_string(bytes, val_pos, 0)?;
                let value = decode_pdf_metadata_bytes(&lit.bytes);
                entries.push(InfoEntry {
                    key: name,
                    value,
                    raw_start: lit.raw_start,
                    raw_end: lit.raw_end,
                    inner_start: lit.inner_start,
                    inner_end: lit.inner_end,
                    is_hex: false,
                });
                pos = lit.raw_end;
            }
            Some(&b'<') if bytes.get(val_pos + 1) != Some(&b'<') => {
                let hex = parse_hex_string(bytes, val_pos, 0)?;
                let value = decode_pdf_metadata_bytes(&hex.bytes);
                entries.push(InfoEntry {
                    key: name,
                    value,
                    raw_start: hex.raw_start,
                    raw_end: hex.raw_end,
                    inner_start: hex.inner_start,
                    inner_end: hex.inner_end,
                    is_hex: true,
                });
                pos = hex.raw_end;
            }
            _ => {
                pos = next;
            }
        }
    }
    Ok(entries)
}

/// Decode PDF metadata string bytes, handling UTF-16BE BOM (`FE FF`) when present.
pub fn decode_pdf_metadata_bytes(raw: &[u8]) -> String {
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        let mut units = Vec::with_capacity((raw.len() - 2) / 2);
        let mut i = 2;
        while i + 1 < raw.len() {
            units.push(u16::from_be_bytes([raw[i], raw[i + 1]]));
            i += 2;
        }
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(raw).into_owned()
}

/// Locate embedded XMP metadata packets (`<?xpacket`, `<x:xmpmeta`, `<xmp`).
pub fn find_xmp_spans(bytes: &[u8]) -> Vec<XmpSpan> {
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let Some((rel_start, kind)) = next_xmp_open(&bytes[pos..]) else {
            break;
        };
        let abs_start = pos + rel_start;
        let abs_end = find_xmp_close(bytes, abs_start, kind);
        spans.push(XmpSpan {
            start: abs_start,
            end: abs_end,
        });
        pos = abs_end;
    }
    spans
}

#[derive(Clone, Copy)]
enum XmpOpenKind {
    XPacket,
    XmpMeta,
    XmpTag,
}

fn next_xmp_open(slice: &[u8]) -> Option<(usize, XmpOpenKind)> {
    let candidates = [
        (find_subslice_ci(slice, b"<?xpacket"), XmpOpenKind::XPacket),
        (find_subslice_ci(slice, b"<x:xmpmeta"), XmpOpenKind::XmpMeta),
        (find_subslice_ci(slice, b"<xmp:"), XmpOpenKind::XmpTag),
    ];
    let mut best: Option<(usize, XmpOpenKind)> = None;
    for (found, kind) in candidates {
        if let Some(idx) = found {
            if best.is_none() || idx < best.map_or(usize::MAX, |(b, _)| b) {
                best = Some((idx, kind));
            }
        }
    }
    best
}

fn find_xmp_close(bytes: &[u8], start: usize, kind: XmpOpenKind) -> usize {
    let tail = &bytes[start..];
    match kind {
        XmpOpenKind::XPacket => {
            if let Some(end_tag) = find_subslice_ci(tail, b"<?xpacket end") {
                if let Some(close) = find_subslice(&tail[end_tag..], b"?>") {
                    return start + end_tag + close + 2;
                }
            }
            if let Some(close) = find_subslice_ci(tail, b"</x:xmpmeta>") {
                return start + close + b"</x:xmpmeta>".len();
            }
        }
        XmpOpenKind::XmpMeta => {
            if let Some(close) = find_subslice_ci(tail, b"</x:xmpmeta>") {
                return start + close + b"</x:xmpmeta>".len();
            }
        }
        XmpOpenKind::XmpTag => {
            if let Some(close) = find_subslice_ci(tail, b"</x:xmpmeta>") {
                return start + close + b"</x:xmpmeta>".len();
            }
            if let Some(close) = find_subslice(tail, b"endstream") {
                return start + close;
            }
        }
    }
    find_subslice(tail, b"endstream").map_or(bytes.len(), |c| start + c)
}

fn collect_text_lines(streams: &[StreamBlock]) -> Vec<String> {
    let mut lines = Vec::new();
    for s in streams {
        for op in &s.text_ops {
            if !op.decoded_text.is_empty() {
                lines.push(op.decoded_text.clone());
            }
        }
    }
    lines
}

/// Check if a token boundary precedes/follows a keyword in a PDF byte stream.
pub fn is_token_boundary(bytes: &[u8], idx: usize) -> bool {
    match bytes.get(idx) {
        None => true,
        Some(&b) => is_pdf_whitespace(b) || is_pdf_delimiter(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_header_and_missing_xref() {
        assert!(matches!(
            validate_header(b"NOT A PDF"),
            Err(FolioError::InvalidHeader)
        ));
        assert!(matches!(
            validate_trailer_anchors(b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n"),
            Err(FolioError::MissingStartXref)
        ));
    }

    #[test]
    fn decodes_utf16be_literal_and_hex_info() {
        let sample = b"/Author (\\376\\377\\000S\\000e\\000c) /Title <FEFF0054006F0070>";
        let entries = find_info_entries(sample).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].value, "Sec");
        assert_eq!(entries[1].value, "Top");
    }

    #[test]
    fn counts_pages_excluding_pages_parent() {
        let sample = b"<< /Type /Pages /Count 2 >> << /Type /Page >> << /Type /Page >>";
        assert_eq!(count_pages(sample), 2);
    }
}
