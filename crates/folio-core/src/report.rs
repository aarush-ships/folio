//! Workbench-facing reports built on top of the core inspector and redactor:
//! classic `xref` entries, byte diffs, decoy notes, per-term audit counts, and
//! SHA-256 checksums. Everything here is read-only over the core results.

use crate::lexer::is_pdf_whitespace;
use crate::parser::validate_header;
use crate::sha256::sha256_hex;
use crate::{
    audit_pdf, escape_json_str, find_all_subslice, find_subslice, inspect_pdf, parse_ascii_int,
    redact_pdf, FolioError, PdfInspection, RedactOptions, RedactedSpan,
};

/// One row of a classic cross-reference table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrefEntry {
    pub object_number: usize,
    pub offset: usize,
    pub generation: usize,
    pub in_use: bool,
    pub header_valid: bool,
}

/// Contiguous range of bytes changed by a redaction pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteDiff {
    pub offset: usize,
    pub location: String,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

impl ByteDiff {
    /// Offset formatted as `0x01D0`.
    pub fn offset_hex(&self) -> String {
        format!("0x{:04X}", self.offset)
    }
}

/// Workbench inspection: core inspection plus gate status and structural detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionReport {
    pub byte_len: usize,
    pub version: String,
    pub error_code: Option<&'static str>,
    pub error_message: Option<String>,
    pub xref: Vec<XrefEntry>,
    pub decoy_notes: Vec<String>,
    pub inspection: Option<PdfInspection>,
}

impl InspectionReport {
    /// `true` when the structural and filter gates passed.
    pub fn ok(&self) -> bool {
        self.error_code.is_none()
    }
}

/// Status of a workbench redaction run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionStatus {
    VerifiedClean,
    AuditFailed,
    Blocked,
}

impl RedactionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedClean => "VerifiedClean",
            Self::AuditFailed => "AuditFailed",
            Self::Blocked => "Blocked",
        }
    }
}

/// Per-term before/after hit counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermAudit {
    pub term: String,
    pub hits_before: usize,
    pub hits_after: usize,
}

/// Full outcome of a workbench redaction run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionReport {
    pub status: RedactionStatus,
    pub error_code: Option<&'static str>,
    pub error_message: Option<String>,
    pub original_len: usize,
    pub redacted: Vec<u8>,
    pub diffs: Vec<ByteDiff>,
    pub total_overwritten: usize,
    pub remaining: usize,
    pub xref_preserved: bool,
    pub terms: Vec<TermAudit>,
    pub sha256_before: String,
    pub sha256_after: String,
    pub after: Option<InspectionReport>,
}

/// Stable gate code for a core error.
pub fn error_code(err: &FolioError) -> &'static str {
    match err {
        FolioError::EncryptedDocument => "EncryptedPdf",
        FolioError::UnsupportedFilter { filter } if filter == "ObjStm" => "UnsupportedObjStm",
        FolioError::UnsupportedFilter { .. } => "UnsupportedFilter",
        FolioError::AuditFailed { .. } => "AuditFailed",
        FolioError::EmptyPattern => "EmptyPattern",
        FolioError::InputTooLarge { .. } => "InputTooLarge",
        FolioError::Io(_) => "Io",
        _ => "InvalidPdf",
    }
}

fn read_token(bytes: &[u8], mut pos: usize) -> (Option<&[u8]>, usize) {
    while pos < bytes.len() && is_pdf_whitespace(bytes[pos]) {
        pos += 1;
    }
    let start = pos;
    while pos < bytes.len() && !is_pdf_whitespace(bytes[pos]) {
        pos += 1;
    }
    if start == pos {
        return (None, pos);
    }
    (Some(&bytes[start..pos]), pos)
}

fn read_usize(bytes: &[u8], pos: usize) -> (Option<usize>, usize) {
    let (token, next) = read_token(bytes, pos);
    let value = token
        .and_then(parse_ascii_int)
        .and_then(|v| usize::try_from(v).ok());
    (value, next)
}

fn startxref_value(bytes: &[u8]) -> Option<usize> {
    let anchor = crate::parser::validate_trailer_anchors(bytes).ok()?;
    read_usize(bytes, anchor + b"startxref".len()).0
}

fn header_matches(bytes: &[u8], offset: usize, object_number: usize, generation: usize) -> bool {
    let expected = format!("{object_number} {generation} obj");
    bytes
        .get(offset..offset + expected.len())
        .is_some_and(|slice| slice == expected.as_bytes())
}

fn read_xref_row(bytes: &[u8], pos: usize, object_number: usize) -> Option<(XrefEntry, usize)> {
    let (offset, pos) = read_usize(bytes, pos);
    let (generation, pos) = read_usize(bytes, pos);
    let (kind, pos) = read_token(bytes, pos);
    let (offset, generation, kind) = (offset?, generation?, kind?);
    let in_use = kind == b"n";
    let header_valid = !in_use || header_matches(bytes, offset, object_number, generation);
    let entry = XrefEntry {
        object_number,
        offset,
        generation,
        in_use,
        header_valid,
    };
    Some((entry, pos))
}

/// Parse the classic `xref` table referenced by the final `startxref`.
/// Returns an empty list when the table is absent or malformed.
pub fn xref_entries(bytes: &[u8]) -> Vec<XrefEntry> {
    let mut entries = Vec::new();
    let Some(start) = startxref_value(bytes) else {
        return entries;
    };
    let (keyword, mut pos) = read_token(bytes, start);
    if keyword != Some(b"xref".as_slice()) {
        return entries;
    }
    loop {
        let (first, after_first) = read_usize(bytes, pos);
        let (count, after_count) = read_usize(bytes, after_first);
        let (Some(first), Some(count)) = (first, count) else {
            break;
        };
        pos = after_count;
        for object_number in first..first + count {
            let Some((entry, next)) = read_xref_row(bytes, pos, object_number) else {
                return entries;
            };
            entries.push(entry);
            pos = next;
        }
    }
    entries
}

/// Mask balanced literal strings `( ... )` so dictionary scans ignore decoy tokens.
fn mask_literals(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut depth = 0usize;
    let mut escaped = false;
    for b in out.iter_mut() {
        let original = *b;
        if depth > 0 {
            *b = b' ';
        }
        if escaped {
            escaped = false;
            continue;
        }
        match original {
            b'\\' if depth > 0 => escaped = true,
            b'(' => depth += 1,
            b')' if depth > 0 => depth -= 1,
            _ => {}
        }
    }
    out
}

fn object_number_before(bytes: &[u8], pos: usize) -> String {
    let window_start = pos.saturating_sub(4096);
    let window = &bytes[window_start..pos];
    let hits = find_all_subslice(window, b" obj", false);
    let Some(rel) = hits.last() else {
        return "?".to_string();
    };
    let head = &window[..*rel];
    let line_start = head.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let label = String::from_utf8_lossy(&head[line_start..]).to_string();
    label.split(' ').next().unwrap_or("?").to_string()
}

/// Human-readable notes for decoys the parser saw and safely ignored.
pub fn decoy_notes(bytes: &[u8]) -> Vec<String> {
    let mut notes = Vec::new();
    let masked = mask_literals(bytes);
    for pos in find_all_subslice(bytes, b"/Filter", false) {
        if masked.get(pos) == Some(&b' ') {
            let obj = object_number_before(bytes, pos);
            notes.push(format!(
                "Object {obj}: ignored decoy /Filter token inside a literal string."
            ));
        }
    }
    for pos in find_all_subslice(bytes, b"(endstream)", false) {
        let obj = object_number_before(bytes, pos);
        notes.push(format!(
            "Object {obj}: literal (endstream) inside stream did not truncate /Length."
        ));
    }
    notes
}

/// Inspect bytes for the workbench, never failing: gate errors become report fields.
pub fn inspect_report(bytes: &[u8]) -> InspectionReport {
    let version = validate_header(bytes).unwrap_or_else(|_| "unknown".to_string());
    let (inspection, error_code, error_message) = match inspect_pdf(bytes) {
        Ok(found) => (Some(found), None, None),
        Err(err) => (None, Some(self::error_code(&err)), Some(err.to_string())),
    };
    InspectionReport {
        byte_len: bytes.len(),
        version,
        error_code,
        error_message,
        xref: xref_entries(bytes),
        decoy_notes: decoy_notes(bytes),
        inspection,
    }
}

fn merge_spans(spans: &[RedactedSpan]) -> Vec<RedactedSpan> {
    let mut sorted = spans.to_vec();
    sorted.sort_by_key(|s| (s.start, s.end));
    let mut merged: Vec<RedactedSpan> = Vec::new();
    for span in sorted {
        match merged.last_mut() {
            Some(last) if span.start <= last.end && span.location == last.location => {
                last.end = last.end.max(span.end);
            }
            Some(last) if span.start < last.end => {
                last.end = last.end.max(span.end);
            }
            _ => merged.push(span),
        }
    }
    merged
}

/// Contiguous changed byte ranges between `original` and `redacted`.
pub fn byte_diffs(original: &[u8], redacted: &[u8], spans: &[RedactedSpan]) -> Vec<ByteDiff> {
    merge_spans(spans)
        .into_iter()
        .filter_map(|span| {
            let before = original.get(span.start..span.end)?;
            let after = redacted.get(span.start..span.end)?;
            (before != after).then(|| ByteDiff {
                offset: span.start,
                location: span.location,
                before: before.to_vec(),
                after: after.to_vec(),
            })
        })
        .collect()
}

/// Space-separated uppercase hex of `bytes`.
pub fn hex_spaced(bytes: &[u8]) -> String {
    let parts: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    parts.join(" ")
}

/// Printable ASCII preview, with non-printable bytes shown as `.`.
pub fn ascii_preview(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| match b {
            0x20..=0x7E => *b as char,
            _ => '.',
        })
        .collect()
}

fn distinct_hits(bytes: &[u8], term: &str) -> usize {
    let patterns = vec![term.to_string()];
    let Ok(report) = audit_pdf(bytes, &patterns, false) else {
        return 0;
    };
    let mut offsets: Vec<usize> = report.matches.iter().map(|m| m.offset).collect();
    offsets.sort_unstable();
    offsets.dedup();
    offsets.len()
}

fn term_audits(original: &[u8], redacted: &[u8], terms: &[String]) -> Vec<TermAudit> {
    terms
        .iter()
        .map(|term| TermAudit {
            term: term.clone(),
            hits_before: distinct_hits(original, term),
            hits_after: distinct_hits(redacted, term),
        })
        .collect()
}

fn blocked_report(bytes: &[u8], err: &FolioError, terms: &[String]) -> RedactionReport {
    let remaining = match err {
        FolioError::AuditFailed { remaining } => *remaining,
        _ => 0,
    };
    let status = if remaining > 0 {
        RedactionStatus::AuditFailed
    } else {
        RedactionStatus::Blocked
    };
    let sha = sha256_hex(bytes);
    RedactionReport {
        status,
        error_code: Some(error_code(err)),
        error_message: Some(err.to_string()),
        original_len: bytes.len(),
        redacted: Vec::new(),
        diffs: Vec::new(),
        total_overwritten: 0,
        remaining,
        xref_preserved: false,
        terms: term_audits(bytes, bytes, terms),
        sha256_before: sha.clone(),
        sha256_after: sha,
        after: None,
    }
}

/// Redact `terms` from `bytes`, verify, and produce a workbench report.
pub fn redact_report(bytes: &[u8], terms: &[String], options: RedactOptions) -> RedactionReport {
    let result = match redact_pdf(bytes, terms, options) {
        Ok(result) => result,
        Err(err) => return blocked_report(bytes, &err, terms),
    };
    let diffs = byte_diffs(bytes, &result.redacted_bytes, &result.spans);
    let total_overwritten = diffs.iter().map(|d| d.before.len()).sum();
    let xref_preserved = result.redacted_bytes.len() == bytes.len()
        && xref_entries(bytes) == xref_entries(&result.redacted_bytes);
    RedactionReport {
        status: RedactionStatus::VerifiedClean,
        error_code: None,
        error_message: None,
        original_len: bytes.len(),
        terms: term_audits(bytes, &result.redacted_bytes, terms),
        sha256_before: sha256_hex(bytes),
        sha256_after: sha256_hex(&result.redacted_bytes),
        after: Some(inspect_report(&result.redacted_bytes)),
        remaining: result.audit.remaining,
        diffs,
        total_overwritten,
        xref_preserved,
        redacted: result.redacted_bytes,
    }
}

fn json_opt(value: Option<&str>) -> String {
    value.map_or_else(
        || "null".to_string(),
        |v| format!("\"{}\"", escape_json_str(v)),
    )
}

impl RedactionReport {
    /// Deterministic audit JSON (timestamp supplied by the caller).
    pub fn to_json(&self, file_name: &str, timestamp: &str) -> String {
        let terms: Vec<String> = self
            .terms
            .iter()
            .map(|t| {
                format!(
                    "{{\"term\":\"{}\",\"hitsBefore\":{},\"hitsAfter\":{}}}",
                    escape_json_str(&t.term),
                    t.hits_before,
                    t.hits_after
                )
            })
            .collect();
        let diffs: Vec<String> = self
            .diffs
            .iter()
            .map(|d| {
                format!(
                    "{{\"offset\":{},\"region\":\"{}\",\"length\":{},\"beforeHex\":\"{}\",\"afterHex\":\"{}\"}}",
                    d.offset,
                    escape_json_str(&d.location),
                    d.before.len(),
                    hex_spaced(&d.before),
                    hex_spaced(&d.after)
                )
            })
            .collect();
        format!(
            "{{\n  \"tool\": \"Folio\",\n  \"engine\": \"Rust\",\n  \"fileName\": \"{}\",\n  \"status\": \"{}\",\n  \"errorCode\": {},\n  \"originalBytes\": {},\n  \"redactedBytes\": {},\n  \"byteLengthPreserved\": {},\n  \"xrefOffsetsPreserved\": {},\n  \"totalBytesOverwritten\": {},\n  \"remainingMatches\": {},\n  \"sha256Before\": \"{}\",\n  \"sha256After\": \"{}\",\n  \"timestamp\": \"{}\",\n  \"terms\": [{}],\n  \"diffs\": [{}]\n}}\n",
            escape_json_str(file_name),
            self.status.as_str(),
            json_opt(self.error_code),
            self.original_len,
            self.redacted.len(),
            self.redacted.len() == self.original_len,
            self.xref_preserved,
            self.total_overwritten,
            self.remaining,
            self.sha256_before,
            self.sha256_after,
            escape_json_str(timestamp),
            terms.join(","),
            diffs.join(",")
        )
    }
}

/// `true` when `needle` occurs anywhere in `haystack` (convenience for UI checks).
pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find_subslice(haystack, needle).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{encrypted_pdf, flate_pdf, sample_pdf, SAMPLE_TARGETS};

    fn targets() -> Vec<String> {
        SAMPLE_TARGETS.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sample_redaction_verifies_clean_with_exact_length() {
        let pdf = sample_pdf();
        let report = redact_report(&pdf, &targets(), RedactOptions::default());
        assert_eq!(report.status, RedactionStatus::VerifiedClean);
        assert_eq!(report.redacted.len(), pdf.len());
        assert_eq!(report.remaining, 0);
        assert!(report.xref_preserved);
        assert!(report
            .terms
            .iter()
            .all(|t| t.hits_before > 0 && t.hits_after == 0));
        for term in SAMPLE_TARGETS {
            assert!(
                !contains(&report.redacted, term.as_bytes()),
                "{term} survived"
            );
        }
        assert_ne!(report.sha256_before, report.sha256_after);
        assert_eq!(report.sha256_after.len(), 64);
    }

    #[test]
    fn diffs_are_merged_and_overwrite_with_spaces_or_hex20() {
        let pdf = sample_pdf();
        let report = redact_report(&pdf, &targets(), RedactOptions::default());
        assert!(!report.diffs.is_empty());
        assert!(report.diffs.len() < 40);
        let sum: usize = report.diffs.iter().map(|d| d.before.len()).sum();
        assert_eq!(sum, report.total_overwritten);
        for diff in &report.diffs {
            assert!(diff
                .after
                .iter()
                .all(|b| *b == b' ' || *b == b'2' || *b == b'0'));
            assert_eq!(diff.before.len(), diff.after.len());
        }
    }

    #[test]
    fn flate_fixture_is_blocked_with_unsupported_filter() {
        let report = inspect_report(&flate_pdf());
        assert_eq!(report.error_code, Some("UnsupportedFilter"));
        let redaction = redact_report(&flate_pdf(), &targets(), RedactOptions::default());
        assert_eq!(redaction.status, RedactionStatus::Blocked);
        assert!(redaction.redacted.is_empty());
    }

    #[test]
    fn encrypted_fixture_is_blocked_as_encrypted_pdf() {
        let report = inspect_report(&encrypted_pdf());
        assert_eq!(report.error_code, Some("EncryptedPdf"));
        assert!(!report.ok());
    }

    #[test]
    fn decoy_notes_report_note_filter_and_endstream_literal() {
        let notes = decoy_notes(&sample_pdf());
        assert_eq!(notes.len(), 2);
        assert!(notes[0].starts_with("Object 5: ignored decoy /Filter"));
        assert!(notes[1].starts_with("Object 5: literal (endstream)"));
    }

    #[test]
    fn audit_json_has_status_and_lengths() {
        let pdf = sample_pdf();
        let report = redact_report(&pdf, &targets(), RedactOptions::default());
        let json = report.to_json("sample.pdf", "2026-01-01T00:00:00Z");
        assert!(json.contains("\"status\": \"VerifiedClean\""));
        assert!(json.contains(&format!("\"originalBytes\": {}", pdf.len())));
        assert!(json.contains("\"byteLengthPreserved\": true"));
    }

    #[test]
    fn invalid_header_reports_invalid_pdf() {
        let report = inspect_report(b"hello world, not a pdf");
        assert_eq!(report.error_code, Some("InvalidPdf"));
        assert_eq!(report.version, "unknown");
        assert!(report.xref.is_empty());
    }
}
