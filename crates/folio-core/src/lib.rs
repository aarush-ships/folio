//! `folio-core` — Pure Rust (`std`-only) PDF inspector, equal-length byte redactor,
//! and fail-closed byte auditor.
//!
//! Core invariant: never draw cosmetic overlays over live PDF text. Every matched
//! secret in content streams (`Tj`/`TJ`), Info dictionary metadata, and embedded XMP
//! packets is replaced in-place with equal-length ASCII spaces (`0x20`) so `xref`
//! byte offsets and stream `/Length` values remain intact. A mandatory post-redaction
//! byte audit fails closed (`FolioError::AuditFailed`) on any surviving occurrence.

pub mod fixtures;
pub mod lexer;
pub mod parser;
pub mod redact;
pub mod report;
pub mod sha256;
pub mod stream;

use std::error::Error;
use std::fmt;
use std::io;

pub use parser::{InfoEntry, PdfInspection};
pub use redact::{AuditMatch, AuditReport, RedactOptions, RedactResult, RedactedSpan};

/// Maximum input size accepted by `folio-core` (64 MiB) to bound memory on 4 GB workstations.
pub const MAX_PDF_BYTES: usize = 64 * 1024 * 1024;

/// Maximum nesting depth for PDF literal string parentheses to prevent DoS.
pub const MAX_PAREN_DEPTH: usize = 64;

/// Typed domain errors for `folio-core`. All operations fail closed.
#[derive(Debug)]
pub enum FolioError {
    InvalidHeader,
    MissingStartXref,
    MalformedObject { offset: usize, detail: &'static str },
    UnsupportedFilter { filter: String },
    EncryptedDocument,
    EmptyPattern,
    InputTooLarge { size: usize, max: usize },
    AuditFailed { remaining: usize },
    Io(io::Error),
}

impl fmt::Display for FolioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHeader => write!(
                f,
                "invalid PDF header: missing %PDF-x.y within first 1024 bytes"
            ),
            Self::MissingStartXref => write!(f, "missing startxref or %%EOF trailer anchor"),
            Self::MalformedObject { offset, detail } => {
                write!(f, "malformed PDF object at byte offset {offset}: {detail}")
            }
            Self::UnsupportedFilter { filter } => {
                write!(
                    f,
                    "unsupported stream filter '{filter}': fail-closed in Folio v1"
                )
            }
            Self::EncryptedDocument => write!(
                f,
                "encrypted PDF (/Encrypt) is rejected fail-closed in Folio v1"
            ),
            Self::EmptyPattern => write!(
                f,
                "redaction pattern must be non-empty and contain non-whitespace bytes"
            ),
            Self::InputTooLarge { size, max } => {
                write!(
                    f,
                    "input size {size} bytes exceeds safety limit of {max} bytes"
                )
            }
            Self::AuditFailed { remaining } => {
                write!(
                    f,
                    "post-redaction byte audit failed: {remaining} surviving match(es) detected"
                )
            }
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl Error for FolioError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for FolioError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Inspect a PDF byte buffer without mutating it.
pub fn inspect_pdf(bytes: &[u8]) -> Result<PdfInspection, FolioError> {
    parser::inspect_document(bytes)
}

/// Redact all `patterns` from `bytes` using equal-length ASCII space substitution,
/// then run a mandatory fail-closed byte audit.
pub fn redact_pdf(
    bytes: &[u8],
    patterns: &[String],
    options: RedactOptions,
) -> Result<RedactResult, FolioError> {
    redact::redact_document(bytes, patterns, options)
}

/// Audit a PDF byte buffer for any surviving occurrences of `patterns`.
pub fn audit_pdf(
    bytes: &[u8],
    patterns: &[String],
    case_insensitive: bool,
) -> Result<AuditReport, FolioError> {
    redact::audit_document(bytes, patterns, case_insensitive)
}

/// Shared byte-slice search (exact case-sensitive match).
pub fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Shared byte-slice search (ASCII case-insensitive match).
pub fn find_subslice_ci(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

/// Find all non-overlapping occurrences of `needle` in `haystack`.
pub fn find_all_subslice(haystack: &[u8], needle: &[u8], case_insensitive: bool) -> Vec<usize> {
    let mut offsets = Vec::new();
    if needle.is_empty() || needle.len() > haystack.len() {
        return offsets;
    }
    let mut pos = 0;
    while pos + needle.len() <= haystack.len() {
        let found = if case_insensitive {
            find_subslice_ci(&haystack[pos..], needle)
        } else {
            find_subslice(&haystack[pos..], needle)
        };
        match found {
            Some(rel) => {
                let abs = pos + rel;
                offsets.push(abs);
                pos = abs + needle.len();
            }
            None => break,
        }
    }
    offsets
}

/// Parse a signed base-10 ASCII integer from a trimmed byte slice without panicking.
pub fn parse_ascii_int(bytes: &[u8]) -> Option<i64> {
    let trimmed = trim_ascii_whitespace(bytes);
    if trimmed.is_empty() {
        return None;
    }
    let text = std::str::from_utf8(trimmed).ok()?;
    text.parse::<i64>().ok()
}

/// Trim leading and trailing PDF whitespace bytes.
pub fn trim_ascii_whitespace(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !lexer::is_pdf_whitespace(*b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !lexer::is_pdf_whitespace(*b))
        .map_or(start, |idx| idx + 1);
    &bytes[start..end]
}

/// Escape a string for safe JSON emission without external crates.
pub fn escape_json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Validate input byte buffer against global size ceiling.
pub fn check_size_limit(bytes: &[u8]) -> Result<(), FolioError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(FolioError::InputTooLarge {
            size: bytes.len(),
            max: MAX_PDF_BYTES,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_subslice_exact_and_ci() {
        let data = b"Hello Secret WORLD secret";
        assert_eq!(find_subslice(data, b"Secret"), Some(6));
        assert_eq!(find_subslice(data, b"SECRET"), None);
        assert_eq!(find_subslice_ci(data, b"SECRET"), Some(6));
        assert_eq!(find_subslice(data, b""), None);
        assert_eq!(find_all_subslice(data, b"secret", true), vec![6, 19]);
        assert_eq!(find_all_subslice(data, b"secret", false), vec![19]);
    }

    #[test]
    fn parse_ascii_int_boundaries() {
        assert_eq!(parse_ascii_int(b"  42 \r\n"), Some(42));
        assert_eq!(parse_ascii_int(b"-15"), Some(-15));
        assert_eq!(parse_ascii_int(b""), None);
        assert_eq!(parse_ascii_int(b"12a"), None);
    }

    #[test]
    fn escape_json_str_handles_controls() {
        assert_eq!(escape_json_str("a\"b\\c\n\x07"), "a\\\"b\\\\c\\n\\u0007");
    }
}
