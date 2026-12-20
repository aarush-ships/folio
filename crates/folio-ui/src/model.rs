//! Presentation helpers shared by the workbench and the landing-page previews.

use folio_core::fixtures::SAMPLE_TARGETS;
use folio_core::report::InspectionReport;

/// One `/Info` row as shown in the metadata table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaRow {
    pub key: String,
    pub encoding: &'static str,
    pub value: String,
}

/// Default sample targets as owned strings.
pub fn default_targets() -> Vec<String> {
    SAMPLE_TARGETS.iter().map(|s| (*s).to_string()).collect()
}

fn encoding(bytes: &[u8], start: usize, is_hex: bool) -> &'static str {
    if !is_hex {
        return "ascii";
    }
    let bom = bytes.get(start..start + 4);
    if bom.is_some_and(|b| b.eq_ignore_ascii_case(b"FEFF")) {
        "utf16be"
    } else {
        "hex"
    }
}

/// `/Info` dictionary rows for `bytes`.
pub fn meta_rows(bytes: &[u8], report: &InspectionReport) -> Vec<MetaRow> {
    let Some(inspection) = &report.inspection else {
        return Vec::new();
    };
    inspection
        .info_entries
        .iter()
        .map(|e| MetaRow {
            key: e.key.clone(),
            encoding: encoding(bytes, e.inner_start, e.is_hex),
            value: e.value.trim_start_matches('\u{feff}').to_string(),
        })
        .collect()
}

/// Display value for an Info entry, flagging fully blanked values.
pub fn meta_display(value: &str) -> String {
    if value.trim().is_empty() {
        "[all 0x20 / 0020 spaces]".to_string()
    } else {
        value.to_string()
    }
}

/// Raw XMP packet text (lossy UTF-8), concatenated across packets.
pub fn xmp_text(bytes: &[u8], report: &InspectionReport) -> String {
    let Some(inspection) = &report.inspection else {
        return String::new();
    };
    inspection
        .xmp_spans
        .iter()
        .filter_map(|span| bytes.get(span.start..span.end))
        .map(|slice| String::from_utf8_lossy(slice).trim().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Extracted text operators for display.
pub fn extracted_lines(report: &InspectionReport) -> Vec<String> {
    report
        .inspection
        .as_ref()
        .map(|i| i.extracted_text.clone())
        .unwrap_or_default()
}

/// `01  line` numbering used by the extracted-text panes.
pub fn numbered(lines: &[String]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{:02}  {}", i + 1, line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Stream count for the structural gate.
pub fn stream_count(report: &InspectionReport) -> usize {
    report.inspection.as_ref().map_or(0, |i| i.stream_count)
}

/// `name.pdf` → `name` (fallback `document`).
pub fn base_name(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    let base = if lower.ends_with(".pdf") {
        &file_name[..file_name.len() - 4]
    } else {
        file_name
    };
    if base.is_empty() {
        "document".to_string()
    } else {
        base.to_string()
    }
}

/// First `n` characters of a hex string (diff table cell preview).
pub fn clip(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn json_str(value: &str) -> String {
    format!("\"{}\"", folio_core::escape_json_str(value))
}

/// Audit JSON for a document that was inspected but not redacted.
pub fn inspection_json(file_name: &str, report: &InspectionReport, timestamp: &str) -> String {
    let status = if report.ok() {
        "InspectedClean"
    } else {
        "Blocked"
    };
    let code = report
        .error_code
        .map_or_else(|| "null".to_string(), json_str);
    let message = report
        .error_message
        .as_deref()
        .map_or_else(|| "null".to_string(), json_str);
    format!(
        "{{\n  \"tool\": \"Folio\",\n  \"engine\": \"Rust\",\n  \"fileName\": {},\n  \"status\": \"{}\",\n  \"errorCode\": {},\n  \"errorMessage\": {},\n  \"byteLength\": {},\n  \"pdfVersion\": {},\n  \"xrefCount\": {},\n  \"timestamp\": {}\n}}\n",
        json_str(file_name),
        status,
        code,
        message,
        report.byte_len,
        json_str(&report.version),
        report.xref.len(),
        json_str(timestamp)
    )
}
