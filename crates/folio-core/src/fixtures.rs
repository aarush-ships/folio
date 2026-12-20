//! Built-in uncompressed PDF fixtures used by the workbench, the CLI tests, and the
//! landing-page previews. Every fixture is generated deterministically in `std`.

/// Default target strings planted inside [`sample_pdf`].
pub const SAMPLE_TARGETS: [&str; 6] = [
    "123-45-6789",
    "Elena Rostova",
    "ACCT-9941-8820",
    "RTN-021000021",
    "SECRET",
    "CLASSIFIED",
];

/// Encode `text` as an uppercase UTF-16BE hex string prefixed with the `FEFF` BOM.
pub fn utf16be_hex(text: &str) -> String {
    let mut out = String::from("FEFF");
    for unit in text.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out
}

/// Assemble numbered objects into a PDF with an exact classic `xref` table.
pub fn build_pdf(objects: &[String], trailer_extra: &str) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (idx, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", idx + 1, body).as_bytes());
    }
    let xref_offset = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        tail.push_str(&format!("{offset:010} 00000 n \n"));
    }
    tail.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R{} >>\nstartxref\n{}\n%%EOF\n",
        objects.len() + 1,
        trailer_extra,
        xref_offset
    ));
    out.extend_from_slice(tail.as_bytes());
    out
}

fn stream_object(dict_extra: &str, data: &str) -> String {
    format!(
        "<< /Length {}{} >>\nstream\n{}\nendstream",
        data.len(),
        dict_extra,
        data
    )
}

fn sample_content_stream() -> String {
    [
        "BT",
        "/F1 12 Tf",
        "54 740 Td",
        "(CONFIDENTIAL HR MEMORANDUM - UNCOMPRESSED FIXTURE) Tj",
        "0 -20 Td",
        "(Employee: Elena Rostova) Tj",
        "0 -20 Td",
        "[(SSN: ) (123-) -40 (45-) 20 (6789)] TJ",
        "0 -20 Td",
        "(Account: ACCT-9941-8820) '",
        "0 -20 Td",
        "0 0 (Routing: RTN-021000021) \"",
        "0 -20 Td",
        "<534543524554> Tj",
        "0 -20 Td",
        "<43 4C 41 53 53 49 46 49 45 44> Tj",
        "0 -20 Td",
        "(Parser note: literal (endstream) text is not a terminator) Tj",
        "ET",
    ]
    .join("\n")
}

fn sample_xmp_packet() -> String {
    [
        "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "  <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "    <rdf:Description xmlns:dc=\"http://purl.org/dc/elements/1.1/\">",
        "      <dc:title>Exit Record Elena Rostova</dc:title>",
        "      <dc:description>Internal audit token 123-45-6789 and ACCT-9941-8820</dc:description>",
        "    </rdf:Description>",
        "  </rdf:RDF>",
        "</x:xmpmeta>",
        "<?xpacket end=\"w\"?>",
    ]
    .join("\n")
}

/// HR memo fixture: split kerning `TJ`, `'` and `"` operators, hex strings with
/// whitespace, a literal `(endstream)` decoy, a `/Note` filter decoy, UTF-16BE
/// `/Author`, and an XMP packet.
pub fn sample_pdf() -> Vec<u8> {
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 6 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        stream_object(" /Note (<< /Filter /FlateDecode >>)", &sample_content_stream()),
        stream_object(" /Type /Metadata /Subtype /XML", &sample_xmp_packet()),
        format!(
            "<< /Title (HR Record - 123-45-6789) /Author <{}> /Subject (Payroll Review ACCT-9941-8820) /Keywords (SECRET, Elena Rostova) /Creator (Folio Fixture Generator) /Producer (Folio std-only) >>",
            utf16be_hex("Elena Rostova")
        ),
    ];
    build_pdf(&objects, " /Info 7 0 R")
}

/// Fixture whose content stream declares `/FlateDecode` (must be blocked).
pub fn flate_pdf() -> Vec<u8> {
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_string(),
        stream_object(" /Filter /FlateDecode", "x\u{1}placeholder"),
    ];
    build_pdf(&objects, "")
}

/// Fixture with an `/Encrypt` trailer reference (must be blocked).
pub fn encrypted_pdf() -> Vec<u8> {
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_string(),
        stream_object("", "BT /F1 12 Tf 54 740 Td (Protected) Tj ET"),
        "<< /Filter /Standard /V 2 /R 3 /Length 128 >>".to_string(),
    ];
    build_pdf(&objects, " /Encrypt 5 0 R")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find_subslice;

    #[test]
    fn utf16be_hex_has_bom_and_units() {
        assert_eq!(utf16be_hex("Ab"), "FEFF00410062");
    }

    #[test]
    fn sample_pdf_xref_offsets_point_at_object_headers() {
        let pdf = sample_pdf();
        assert_eq!(&pdf[..8], b"%PDF-1.4");
        let entries = crate::report::xref_entries(&pdf);
        assert_eq!(entries.len(), 8);
        assert!(entries.iter().skip(1).all(|e| e.in_use && e.header_valid));
        assert_eq!(find_subslice(&pdf, b"/Encrypt"), None);
    }

    #[test]
    fn blocked_fixtures_contain_their_trigger() {
        assert!(find_subslice(&flate_pdf(), b"/Filter /FlateDecode").is_some());
        assert!(find_subslice(&encrypted_pdf(), b"/Encrypt 5 0 R").is_some());
    }
}
