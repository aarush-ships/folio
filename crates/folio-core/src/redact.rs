//! Equal-length byte excision engine and mandatory fail-closed post-redaction byte audit.

use crate::lexer::{hex_val, parse_hex_string, parse_literal_string};
use crate::parser::{
    decode_pdf_metadata_bytes, find_info_entries, find_xmp_spans, reject_encrypted_or_objstm,
    validate_header, validate_trailer_anchors,
};
use crate::stream::{extract_stream_text_and_filters, StreamBlock};
use crate::{
    check_size_limit, escape_json_str, find_all_subslice, trim_ascii_whitespace, FolioError,
};

/// Options governing redaction behavior.
#[derive(Debug, Clone, Copy, Default)]
pub struct RedactOptions {
    pub case_insensitive: bool,
    pub scrub_all_xmp: bool,
}

/// Record of a single equal-length byte range replaced with ASCII spaces (`0x20`) or `20` hex pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedSpan {
    pub location: String,
    pub start: usize,
    pub end: usize,
}

/// Outcome of a verified redaction pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactResult {
    pub redacted_bytes: Vec<u8>,
    pub spans: Vec<RedactedSpan>,
    pub xmp_packets_scrubbed: usize,
    pub info_entries_scrubbed: usize,
    pub audit: AuditReport,
}

/// Single match discovered during a byte/stream/metadata audit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditMatch {
    pub pattern: String,
    pub location: String,
    pub offset: usize,
}

/// Result of auditing a PDF buffer against target patterns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub passed: bool,
    pub remaining: usize,
    pub matches: Vec<AuditMatch>,
}

impl AuditReport {
    /// Serialize audit report to deterministic JSON without external crates.
    pub fn to_json(&self) -> String {
        let mut out = format!(
            "{{\"passed\":{},\"remaining\":{},\"matches\":[",
            self.passed, self.remaining
        );
        for (i, m) in self.matches.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"pattern\":\"{}\",\"location\":\"{}\",\"offset\":{}}}",
                escape_json_str(&m.pattern),
                escape_json_str(&m.location),
                m.offset
            ));
        }
        out.push_str("]}");
        out
    }
}

fn validate_patterns(patterns: &[String]) -> Result<Vec<Vec<u8>>, FolioError> {
    if patterns.is_empty() {
        return Err(FolioError::EmptyPattern);
    }
    let mut validated = Vec::with_capacity(patterns.len());
    for p in patterns {
        let raw = p.as_bytes();
        if trim_ascii_whitespace(raw).is_empty() {
            return Err(FolioError::EmptyPattern);
        }
        validated.push(raw.to_vec());
    }
    Ok(validated)
}

/// Encode an ASCII/UTF-8 needle into UTF-16BE bytes (without BOM) for UTF-16BE stream matching.
fn encode_utf16be(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_be_bytes());
    }
    out
}

/// Deterministically excise all pattern matches using equal-length substitution,
/// then run a mandatory fail-closed byte audit.
pub fn redact_document(
    bytes: &[u8],
    patterns: &[String],
    options: RedactOptions,
) -> Result<RedactResult, FolioError> {
    check_size_limit(bytes)?;
    let _ = validate_header(bytes)?;
    let _ = validate_trailer_anchors(bytes)?;
    reject_encrypted_or_objstm(bytes)?;
    let needles = validate_patterns(patterns)?;

    let streams = extract_stream_text_and_filters(bytes)?;
    let info_entries = find_info_entries(bytes)?;
    let xmp_spans = find_xmp_spans(bytes);

    let mut out = bytes.to_vec();
    let mut spans = Vec::new();

    redact_streams(
        &mut out,
        &streams,
        patterns,
        &needles,
        options.case_insensitive,
        &mut spans,
    );
    let info_entries_scrubbed = redact_info_entries(
        &mut out,
        &info_entries,
        &needles,
        options.case_insensitive,
        &mut spans,
    );
    let xmp_packets_scrubbed = redact_xmp_packets(
        &mut out,
        &xmp_spans,
        &needles,
        options.case_insensitive,
        options.scrub_all_xmp,
        &mut spans,
    );

    if out.len() != bytes.len() {
        return Err(FolioError::MalformedObject {
            offset: 0,
            detail: "internal length-preservation invariant violated",
        });
    }

    let audit = audit_document(&out, patterns, options.case_insensitive)?;
    if !audit.passed {
        return Err(FolioError::AuditFailed {
            remaining: audit.remaining,
        });
    }

    Ok(RedactResult {
        redacted_bytes: out,
        spans,
        xmp_packets_scrubbed,
        info_entries_scrubbed,
        audit,
    })
}

fn redact_streams(
    out: &mut [u8],
    streams: &[StreamBlock],
    patterns: &[String],
    needles: &[Vec<u8>],
    case_insensitive: bool,
    spans: &mut Vec<RedactedSpan>,
) {
    for stream in streams {
        for op in &stream.text_ops {
            let is_utf16be = op.decoded_bytes.len() >= 2
                && op.decoded_bytes[0] == 0xFE
                && op.decoded_bytes[1] == 0xFF;
            for (pat, needle) in patterns.iter().zip(needles.iter()) {
                let effective = if is_utf16be {
                    encode_utf16be(pat)
                } else {
                    needle.clone()
                };
                let hits = find_all_subslice(&op.decoded_bytes, &effective, case_insensitive);
                for start_idx in hits {
                    let end_idx = start_idx + effective.len();
                    for &(raw_s, raw_e, is_hex) in &op.byte_sources[start_idx..end_idx] {
                        overwrite_span(out, raw_s, raw_e, is_hex);
                        spans.push(RedactedSpan {
                            location: if op.is_tj_array {
                                "stream:TJ".to_string()
                            } else {
                                "stream:Tj".to_string()
                            },
                            start: raw_s,
                            end: raw_e,
                        });
                    }
                }
            }
        }
    }
}

fn redact_info_entries(
    out: &mut [u8],
    entries: &[crate::parser::InfoEntry],
    needles: &[Vec<u8>],
    case_insensitive: bool,
    spans: &mut Vec<RedactedSpan>,
) -> usize {
    let mut count = 0;
    for entry in entries {
        let val_bytes = entry.value.as_bytes();
        let matched = needles
            .iter()
            .any(|n| !find_all_subslice(val_bytes, n, case_insensitive).is_empty());
        if matched {
            overwrite_span(out, entry.inner_start, entry.inner_end, entry.is_hex);
            spans.push(RedactedSpan {
                location: format!("info:/{}", entry.key),
                start: entry.inner_start,
                end: entry.inner_end,
            });
            count += 1;
        }
    }
    count
}

fn redact_xmp_packets(
    out: &mut [u8],
    xmp_spans: &[crate::parser::XmpSpan],
    needles: &[Vec<u8>],
    case_insensitive: bool,
    scrub_all_xmp: bool,
    spans: &mut Vec<RedactedSpan>,
) -> usize {
    let mut count = 0;
    for span in xmp_spans {
        let slice = &out[span.start..span.end];
        let matched = scrub_all_xmp
            || needles
                .iter()
                .any(|n| !find_all_subslice(slice, n, case_insensitive).is_empty());
        if matched {
            for b in &mut out[span.start..span.end] {
                *b = b' ';
            }
            spans.push(RedactedSpan {
                location: "xmp:packet".to_string(),
                start: span.start,
                end: span.end,
            });
            count += 1;
        }
    }
    count
}

/// Overwrite `[start..end)` in-place while preserving exact byte length and PDF syntax validity.
/// For hex strings `<...>`, preserves whitespace and replaces only hex digits with alternating
/// `'2'`/`'0'` nibbles so nibble alignment is never corrupted.
fn overwrite_span(out: &mut [u8], start: usize, end: usize, is_hex: bool) {
    if start >= end || end > out.len() {
        return;
    }
    if is_hex {
        let mut nibble_idx = 0usize;
        for b in &mut out[start..end] {
            if hex_val(*b).is_some() {
                *b = if nibble_idx.is_multiple_of(2) {
                    b'2'
                } else {
                    b'0'
                };
                nibble_idx += 1;
            }
        }
    } else {
        for b in &mut out[start..end] {
            *b = b' ';
        }
    }
}

/// Run a fail-closed audit across raw PDF bytes, decoded `Tj`/`TJ`/`'`/`"` streams (including UTF-16BE),
/// Info dictionary metadata, and all non-stream literal/hex PDF strings (custom keys, annotations, forms).
pub fn audit_document(
    bytes: &[u8],
    patterns: &[String],
    case_insensitive: bool,
) -> Result<AuditReport, FolioError> {
    check_size_limit(bytes)?;
    let _ = validate_header(bytes)?;
    let _ = validate_trailer_anchors(bytes)?;
    reject_encrypted_or_objstm(bytes)?;
    let needles = validate_patterns(patterns)?;

    let streams = extract_stream_text_and_filters(bytes)?;
    let info_entries = find_info_entries(bytes)?;
    let mut matches = Vec::new();

    for (pat, needle) in patterns.iter().zip(needles.iter()) {
        let utf16_needle = encode_utf16be(pat);
        for offset in find_all_subslice(bytes, needle, case_insensitive) {
            matches.push(AuditMatch {
                pattern: pat.clone(),
                location: "raw_bytes".to_string(),
                offset,
            });
        }
        for stream in &streams {
            for op in &stream.text_ops {
                let is_utf16be = op.decoded_bytes.len() >= 2
                    && op.decoded_bytes[0] == 0xFE
                    && op.decoded_bytes[1] == 0xFF;
                let effective = if is_utf16be { &utf16_needle } else { needle };
                for idx in find_all_subslice(&op.decoded_bytes, effective, case_insensitive) {
                    let raw_offset = op.byte_sources.get(idx).map_or(stream.data_start, |s| s.0);
                    matches.push(AuditMatch {
                        pattern: pat.clone(),
                        location: if op.is_tj_array {
                            "stream:TJ_decoded".to_string()
                        } else {
                            "stream:Tj_decoded".to_string()
                        },
                        offset: raw_offset,
                    });
                }
            }
        }
        for entry in &info_entries {
            if !find_all_subslice(entry.value.as_bytes(), needle, case_insensitive).is_empty() {
                matches.push(AuditMatch {
                    pattern: pat.clone(),
                    location: format!("info:/{}", entry.key),
                    offset: entry.raw_start,
                });
            }
        }
        audit_non_stream_strings(bytes, &streams, pat, needle, case_insensitive, &mut matches);
    }

    let remaining = matches.len();
    Ok(AuditReport {
        passed: remaining == 0,
        remaining,
        matches,
    })
}

/// Scan decoded literal/hex strings outside stream bodies (catches escaped/hex secrets in
/// custom Info keys, form `/V`, or annotation `/Contents`).
fn audit_non_stream_strings(
    bytes: &[u8],
    streams: &[StreamBlock],
    pattern: &str,
    needle: &[u8],
    case_insensitive: bool,
    matches: &mut Vec<AuditMatch>,
) {
    let mut pos = 0;
    while pos < bytes.len() {
        if let Some(s) = streams
            .iter()
            .find(|b| pos >= b.data_start && pos < b.data_end)
        {
            pos = s.data_end;
            continue;
        }
        if bytes[pos] == b'(' {
            if let Ok(lit) = parse_literal_string(bytes, pos, 0) {
                let decoded = decode_pdf_metadata_bytes(&lit.bytes);
                if !find_all_subslice(decoded.as_bytes(), needle, case_insensitive).is_empty() {
                    matches.push(AuditMatch {
                        pattern: pattern.to_string(),
                        location: "pdf_string_decoded".to_string(),
                        offset: lit.raw_start,
                    });
                }
                pos = lit.raw_end;
                continue;
            }
        } else if bytes[pos] == b'<' && bytes.get(pos + 1) != Some(&b'<') {
            if let Ok(hex) = parse_hex_string(bytes, pos, 0) {
                let decoded = decode_pdf_metadata_bytes(&hex.bytes);
                if !find_all_subslice(decoded.as_bytes(), needle, case_insensitive).is_empty() {
                    matches.push(AuditMatch {
                        pattern: pattern.to_string(),
                        location: "pdf_hex_decoded".to_string(),
                        offset: hex.raw_start,
                    });
                }
                pos = hex.raw_end;
                continue;
            }
        }
        pos += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find_subslice;

    fn build_sample_pdf(stream_body: &[u8], extra_obj: &[u8]) -> Vec<u8> {
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        let off1 = pdf.len();
        pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        let off2 = pdf.len();
        pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        let off3 = pdf.len();
        pdf.extend_from_slice(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>\nendobj\n",
        );
        let off4 = pdf.len();
        pdf.extend_from_slice(
            format!("4 0 obj\n<< /Length {} >>\nstream\n", stream_body.len()).as_bytes(),
        );
        pdf.extend_from_slice(stream_body);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
        let off5 = pdf.len();
        pdf.extend_from_slice(
            b"5 0 obj\n<< /Author (SSN 123-45-6789) /Title (Public Report) >>\nendobj\n",
        );
        if !extra_obj.is_empty() {
            pdf.extend_from_slice(extra_obj);
            pdf.push(b'\n');
        }
        let xref_off = pdf.len();
        pdf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for off in [off1, off2, off3, off4, off5] {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size 6 /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref_off}\n%%EOF\n"
            )
            .as_bytes(),
        );
        pdf
    }

    #[test]
    fn redacts_stream_tj_split_tj_hex_whitespace_and_utf16be() {
        let body = b"BT (Keep) Tj [(123-) -12 (45-6789)] TJ <5 3 6563> Tj <FEFF005300650063> Tj ET";
        let pdf = build_sample_pdf(body, b"");
        let res = redact_document(
            &pdf,
            &["123-45-6789".to_string(), "Sec".to_string()],
            RedactOptions::default(),
        )
        .unwrap();

        assert_eq!(res.redacted_bytes.len(), pdf.len());
        assert!(res.audit.passed);
        assert_eq!(
            find_subslice(&res.redacted_bytes, b"<2 0 2020>"),
            Some(find_subslice(&res.redacted_bytes, b"<2 0 2020>").unwrap())
        );
        assert_eq!(find_subslice(&res.redacted_bytes, b"123-45-6789"), None);
    }

    #[test]
    fn fails_closed_on_custom_dict_hex_secret() {
        let pdf = build_sample_pdf(
            b"BT (Public) Tj ET",
            b"6 0 obj\n<< /Company <536563726574> >>\nendobj",
        );
        let err =
            redact_document(&pdf, &["Secret".to_string()], RedactOptions::default()).unwrap_err();
        assert!(matches!(err, FolioError::AuditFailed { remaining } if remaining >= 1));
    }
}
