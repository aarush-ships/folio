//! Property-style tests for the riskiest guarantees of the redactor:
//! nothing outside a redacted span changes, the length never changes, and every
//! way a secret can be encoded is either removed or makes redaction fail closed.

use folio_core::{audit_pdf, redact_pdf, FolioError, RedactOptions};

/// Build a minimal one-page PDF with a correct xref table.
fn pdf_with(stream_body: &[u8], info: &[u8], extra_obj: &[u8]) -> Vec<u8> {
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offs = Vec::new();
    let mut obj = |pdf: &mut Vec<u8>, body: &[u8]| {
        offs.push(pdf.len());
        pdf.extend_from_slice(body);
    };
    obj(
        &mut pdf,
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
    );
    obj(
        &mut pdf,
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
    );
    obj(
        &mut pdf,
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>\nendobj\n",
    );
    let mut s = format!("4 0 obj\n<< /Length {} >>\nstream\n", stream_body.len()).into_bytes();
    s.extend_from_slice(stream_body);
    s.extend_from_slice(b"\nendstream\nendobj\n");
    obj(&mut pdf, &s);
    let mut i = b"5 0 obj\n<< ".to_vec();
    i.extend_from_slice(info);
    i.extend_from_slice(b" >>\nendobj\n");
    obj(&mut pdf, &i);
    if !extra_obj.is_empty() {
        pdf.extend_from_slice(extra_obj);
        pdf.push(b'\n');
    }
    let xref = pdf.len();
    pdf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    pdf
}

fn pats(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| s.to_string()).collect()
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Every byte that differs must sit inside a reported span, and every byte
/// inside a span must be a harmless replacement (space, hex '2'/'0', or kept whitespace).
fn assert_only_spans_changed(before: &[u8], after: &[u8], spans: &[(usize, usize)]) {
    assert_eq!(before.len(), after.len(), "length must never change");
    for (i, (a, b)) in before.iter().zip(after).enumerate() {
        let in_span = spans.iter().any(|&(s, e)| i >= s && i < e);
        if a != b {
            assert!(in_span, "byte {i} changed outside any span");
            assert!(
                matches!(*b, b' ' | b'2' | b'0'),
                "byte {i} replaced with {:?}",
                *b as char
            );
        }
    }
}

fn redact_ok(pdf: &[u8], p: &[&str], opts: RedactOptions) -> Vec<u8> {
    let res = redact_pdf(pdf, &pats(p), opts).expect("redaction should succeed");
    let spans: Vec<_> = res.spans.iter().map(|s| (s.start, s.end)).collect();
    assert_only_spans_changed(pdf, &res.redacted_bytes, &spans);
    assert!(res.audit.passed);
    let again = audit_pdf(&res.redacted_bytes, &pats(p), opts.case_insensitive).unwrap();
    assert!(again.passed, "an independent audit of the output must pass");
    res.redacted_bytes
}

const INFO: &[u8] = b"/Title (Public Report)";

#[test]
fn absent_pattern_leaves_file_byte_identical() {
    let pdf = pdf_with(b"BT (Hello) Tj ET", INFO, b"");
    let res = redact_pdf(&pdf, &pats(&["nothing-here"]), RedactOptions::default()).unwrap();
    assert_eq!(res.redacted_bytes, pdf);
    assert!(res.spans.is_empty());
}

#[test]
fn xref_offsets_and_stream_length_survive() {
    let body = b"BT (card 4111111111111111 ok) Tj ET";
    let pdf = pdf_with(body, INFO, b"");
    let out = redact_ok(&pdf, &["4111111111111111"], RedactOptions::default());
    let tail = |b: &[u8]| b[b.len() - 200.min(b.len())..].to_vec();
    assert_eq!(tail(&out), tail(&pdf), "trailer and startxref untouched");
    assert!(contains(&out, format!("/Length {}", body.len()).as_bytes()));
}

#[test]
fn every_occurrence_is_removed() {
    let pdf = pdf_with(b"BT (a SECRET b SECRET) Tj (SECRET) Tj ET", INFO, b"");
    let out = redact_ok(&pdf, &["SECRET"], RedactOptions::default());
    assert!(!contains(&out, b"SECRET"));
    assert!(contains(&out, b"(a "), "surrounding text is kept");
}

#[test]
fn overlapping_patterns_are_both_removed() {
    let pdf = pdf_with(b"BT (id 123-45-6789 end) Tj ET", INFO, b"");
    let out = redact_ok(&pdf, &["123-45", "45-6789"], RedactOptions::default());
    assert!(!contains(&out, b"123-"));
    assert!(!contains(&out, b"6789"));
}

#[test]
fn case_sensitivity_is_respected_both_ways() {
    let pdf = pdf_with(b"BT (Password: hunter2 HUNTER2) Tj ET", INFO, b"");
    let sensitive = redact_ok(&pdf, &["hunter2"], RedactOptions::default());
    assert!(
        contains(&sensitive, b"HUNTER2"),
        "case-sensitive leaves other case"
    );
    let insensitive = redact_ok(
        &pdf,
        &["hunter2"],
        RedactOptions {
            case_insensitive: true,
            ..Default::default()
        },
    );
    assert!(!contains(&insensitive, b"HUNTER2"));
    assert!(!contains(&insensitive, b"hunter2"));
}

#[test]
fn octal_and_backslash_escapes_are_decoded_and_removed() {
    // (S\145cr\145t) decodes to "Secret".
    let pdf = pdf_with(br"BT (S\145cr\145t) Tj ET", INFO, b"");
    let out = redact_ok(&pdf, &["Secret"], RedactOptions::default());
    assert!(!contains(&out, br"\145"));
}

#[test]
fn secret_split_across_tj_array_with_kerning_is_removed() {
    let pdf = pdf_with(b"BT [(Acc) 120 (ount 99) -40 (12)] TJ ET", INFO, b"");
    let out = redact_ok(&pdf, &["Account 9912"], RedactOptions::default());
    assert!(contains(&out, b"120"), "kerning numbers are kept");
    assert!(!contains(&out, b"Acc"));
}

#[test]
fn hex_string_keeps_nibble_alignment() {
    // <536563726574> is "Secret".
    let pdf = pdf_with(b"BT <536563726574> Tj ET", INFO, b"");
    let out = redact_ok(&pdf, &["Secret"], RedactOptions::default());
    assert!(contains(&out, b"<202020202020>"));
}

#[test]
fn utf16be_text_is_matched_with_non_ascii_pattern() {
    // FEFF + "Café" in UTF-16BE.
    let pdf = pdf_with(b"BT <FEFF0043006100660065> Tj (x) Tj ET", INFO, b"");
    let pdf2 = pdf_with(b"BT <FEFF00430061006600E9> Tj ET", INFO, b"");
    redact_ok(&pdf, &["Cafe"], RedactOptions::default());
    let out = redact_ok(&pdf2, &["Café"], RedactOptions::default());
    assert!(!contains(&out, b"00E9"));
}

#[test]
fn matching_info_entry_is_blanked_and_others_kept() {
    let pdf = pdf_with(
        b"BT (x) Tj ET",
        b"/Author (Jane Doe) /Title (Public Report)",
        b"",
    );
    let out = redact_ok(&pdf, &["Jane"], RedactOptions::default());
    assert!(
        !contains(&out, b"Doe"),
        "the whole matching value is blanked"
    );
    assert!(contains(&out, b"(Public Report)"));
}

#[test]
fn xmp_packet_with_secret_is_scrubbed() {
    let xmp = b"6 0 obj\n<< /Type /Metadata /Subtype /XML /Length 70 >>\nstream\n<?xpacket begin=\"\"?><x:xmpmeta>Jane Doe</x:xmpmeta><?xpacket end=\"w\"?>\nendstream\nendobj";
    let pdf = pdf_with(b"BT (x) Tj ET", INFO, xmp);
    let out = redact_ok(&pdf, &["Jane Doe"], RedactOptions::default());
    assert!(!contains(&out, b"xmpmeta>Jane"));
}

#[test]
fn secret_in_unhandled_place_fails_closed_instead_of_passing() {
    // An annotation /Contents string is not a redaction target, but the audit sees it.
    let annot = b"6 0 obj\n<< /Type /Annot /Contents (call 555-0199) >>\nendobj";
    let pdf = pdf_with(b"BT (x) Tj ET", INFO, annot);
    match redact_pdf(&pdf, &pats(&["555-0199"]), RedactOptions::default()) {
        Err(FolioError::AuditFailed { remaining }) => assert!(remaining >= 1),
        other => panic!("expected AuditFailed, got {other:?}"),
    }
}

#[test]
fn unsupported_inputs_are_rejected_not_half_redacted() {
    let flate = b"6 0 obj\n<< /Length 4 /Filter /FlateDecode >>\nstream\nxxxx\nendstream\nendobj";
    let pdf = pdf_with(b"BT (x) Tj ET", INFO, flate);
    assert!(matches!(
        redact_pdf(&pdf, &pats(&["x"]), RedactOptions::default()),
        Err(FolioError::UnsupportedFilter { .. })
    ));

    let enc = pdf_with(b"BT (x) Tj ET", b"/Title (t) /Encrypt 9 0 R", b"");
    assert!(redact_pdf(&enc, &pats(&["x"]), RedactOptions::default()).is_err());

    let ok = pdf_with(b"BT (x) Tj ET", INFO, b"");
    for bad in [vec![], pats(&[""]), pats(&["   "])] {
        assert!(matches!(
            redact_pdf(&ok, &bad, RedactOptions::default()),
            Err(FolioError::EmptyPattern)
        ));
    }
    assert!(redact_pdf(b"not a pdf", &pats(&["x"]), RedactOptions::default()).is_err());
}

#[test]
fn redacting_twice_is_a_no_op() {
    let pdf = pdf_with(b"BT (token abc123xyz) Tj ET", INFO, b"");
    let once = redact_ok(&pdf, &["abc123xyz"], RedactOptions::default());
    let twice = redact_pdf(&once, &pats(&["abc123xyz"]), RedactOptions::default()).unwrap();
    assert_eq!(twice.redacted_bytes, once);
}

/// Known gap: two separate `Tj` operators render side by side as "123-45-6789",
/// but each is matched on its own, so neither the redactor nor the audit sees the
/// whole secret and the file is reported clean. Remove `#[ignore]` once fixed.
#[test]
#[ignore = "known gap: secrets split across separate Tj operators are missed"]
fn secret_split_across_separate_tj_operators_is_not_reported_clean() {
    let pdf = pdf_with(b"BT (123-) Tj (45-6789) Tj ET", INFO, b"");
    match redact_pdf(&pdf, &pats(&["123-45-6789"]), RedactOptions::default()) {
        Ok(res) => assert!(!res.spans.is_empty(), "redacted nothing and reported clean"),
        Err(FolioError::AuditFailed { .. }) => {}
        Err(other) => panic!("unexpected error {other:?}"),
    }
}
