//! `folio-cli` — Native command-line interface for inspecting, redacting, and auditing PDFs.
//!
//! Exit codes:
//! - 0: verified pass (0 remaining matches)
//! - 1: audit/redaction failed (AuditFailed, UnsupportedFilter, or EncryptedDocument)
//! - 2: CLI usage, I/O, or malformed PDF error

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use folio_core::{audit_pdf, inspect_pdf, redact_pdf, FolioError, RedactOptions, MAX_PDF_BYTES};

const EXIT_PASS: u8 = 0;
const EXIT_AUDIT_FAIL: u8 = 1;
const EXIT_USAGE_OR_IO: u8 = 2;

struct TempFileGuard {
    path: Option<PathBuf>,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = &self.path {
            let _ = fs::remove_file(p);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    ExitCode::from(run(&args))
}

fn run(args: &[String]) -> u8 {
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return EXIT_USAGE_OR_IO;
    };
    match cmd {
        "inspect" => run_inspect(&args[1..]),
        "redact" => run_redact(&args[1..]),
        "audit" => run_audit(&args[1..]),
        "-h" | "--help" | "help" => {
            print_usage();
            EXIT_PASS
        }
        other => {
            eprintln!("error: unknown command '{other}'");
            print_usage();
            EXIT_USAGE_OR_IO
        }
    }
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, FolioError> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_PDF_BYTES as u64 {
        return Err(FolioError::InputTooLarge {
            size: usize::try_from(meta.len()).unwrap_or(usize::MAX),
            max: MAX_PDF_BYTES,
        });
    }
    let file = fs::File::open(path)?;
    let mut buf = Vec::new();
    let limit = (MAX_PDF_BYTES as u64) + 1;
    file.take(limit).read_to_end(&mut buf)?;
    if buf.len() > MAX_PDF_BYTES {
        return Err(FolioError::InputTooLarge {
            size: buf.len(),
            max: MAX_PDF_BYTES,
        });
    }
    Ok(buf)
}

fn run_inspect(args: &[String]) -> u8 {
    if args.len() != 1 {
        eprintln!("usage: folio inspect <file.pdf>");
        return EXIT_USAGE_OR_IO;
    }
    let bytes = match read_bounded(Path::new(&args[0])) {
        Ok(b) => b,
        Err(err) => return report_core_error(&err),
    };
    match inspect_pdf(&bytes) {
        Ok(info) => {
            println!("{}", info.to_json());
            EXIT_PASS
        }
        Err(err) => report_core_error(&err),
    }
}

fn run_redact(args: &[String]) -> u8 {
    if args.len() < 4 {
        eprintln!(
            "usage: folio redact <in.pdf> <out.pdf> --pattern <secret> [--case-insensitive] [--scrub-all-xmp]"
        );
        return EXIT_USAGE_OR_IO;
    }
    let in_path = Path::new(&args[0]);
    let out_path = Path::new(&args[1]);
    let (patterns, case_insensitive, scrub_all_xmp) = match parse_flags(&args[2..]) {
        Ok(parsed) => parsed,
        Err(msg) => {
            eprintln!("error: {msg}");
            return EXIT_USAGE_OR_IO;
        }
    };

    if let Err(msg) = validate_output_path(in_path, out_path) {
        eprintln!("error: {msg}");
        return EXIT_USAGE_OR_IO;
    }

    let bytes = match read_bounded(in_path) {
        Ok(b) => b,
        Err(err) => return report_core_error(&err),
    };

    let options = RedactOptions {
        case_insensitive,
        scrub_all_xmp,
    };
    let result = match redact_pdf(&bytes, &patterns, options) {
        Ok(res) => res,
        Err(err) => return report_core_error(&err),
    };

    if let Err(err) = write_atomic(out_path, &result.redacted_bytes) {
        eprintln!("error: failed to write '{}': {err}", out_path.display());
        return EXIT_USAGE_OR_IO;
    }

    println!(
        "{{\"status\":\"VERIFIED\",\"bytes\":{},\"redacted_spans\":{},\"info_scrubbed\":{},\"xmp_scrubbed\":{},\"remaining\":0}}",
        result.redacted_bytes.len(),
        result.spans.len(),
        result.info_entries_scrubbed,
        result.xmp_packets_scrubbed
    );
    EXIT_PASS
}

fn run_audit(args: &[String]) -> u8 {
    if args.len() < 3 {
        eprintln!(
            "usage: folio audit <file.pdf> --pattern <secret> [--case-insensitive]"
        );
        return EXIT_USAGE_OR_IO;
    }
    let path = Path::new(&args[0]);
    let (patterns, case_insensitive, _) = match parse_flags(&args[1..]) {
        Ok(parsed) => parsed,
        Err(msg) => {
            eprintln!("error: {msg}");
            return EXIT_USAGE_OR_IO;
        }
    };

    let bytes = match read_bounded(path) {
        Ok(b) => b,
        Err(err) => return report_core_error(&err),
    };

    match audit_pdf(&bytes, &patterns, case_insensitive) {
        Ok(report) => {
            println!("{}", report.to_json());
            if report.passed {
                EXIT_PASS
            } else {
                EXIT_AUDIT_FAIL
            }
        }
        Err(err) => report_core_error(&err),
    }
}

fn parse_flags(args: &[String]) -> Result<(Vec<String>, bool, bool), String> {
    let mut patterns = Vec::new();
    let mut case_insensitive = false;
    let mut scrub_all_xmp = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "--pattern" | "-p" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("missing value after --pattern".to_string());
                };
                patterns.push(val.clone());
                i += 2;
            }
            "--case-insensitive" | "-i" => {
                case_insensitive = true;
                i += 1;
            }
            "--scrub-all-xmp" => {
                scrub_all_xmp = true;
                i += 1;
            }
            other => {
                return Err(format!("unrecognized flag '{other}'"));
            }
        }
    }

    if patterns.is_empty() {
        return Err("at least one --pattern <secret> is required".to_string());
    }
    Ok((patterns, case_insensitive, scrub_all_xmp))
}

fn validate_output_path(in_path: &Path, out_path: &Path) -> Result<(), String> {
    if in_path == out_path {
        return Err("refusing in-place overwrite: <in.pdf> and <out.pdf> must differ".to_string());
    }
    if let (Ok(cin), Ok(cout)) = (fs::canonicalize(in_path), fs::canonicalize(out_path)) {
        if cin == cout {
            return Err("refusing in-place overwrite: paths resolve to the same file".to_string());
        }
    }
    if let Ok(meta) = fs::symlink_metadata(out_path) {
        if meta.file_type().is_symlink() {
            return Err("refusing to overwrite symlink destination".to_string());
        }
    }
    Ok(())
}

fn write_atomic(out_path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = out_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("folio_out.pdf");
    let pid = std::process::id();
    let base_nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());

    for attempt in 0u32..8 {
        let tmp_path = parent.join(format!(
            ".{file_name}.{pid}.{base_nonce}.{attempt}.folio.tmp"
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(mut file) => {
                let mut guard = TempFileGuard::new(tmp_path.clone());
                file.write_all(data)?;
                file.sync_all()?;
                drop(file);
                fs::rename(&tmp_path, out_path)?;
                guard.disarm();
                return Ok(());
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create unique temporary output file",
    ))
}

fn report_core_error(err: &FolioError) -> u8 {
    eprintln!("error: {err}");
    match err {
        FolioError::AuditFailed { .. }
        | FolioError::UnsupportedFilter { .. }
        | FolioError::EncryptedDocument => EXIT_AUDIT_FAIL,
        _ => EXIT_USAGE_OR_IO,
    }
}

fn print_usage() {
    eprintln!("Folio v1.0.0 — Quiet, byte-verified PDF inspector & redactor");
    eprintln!("Commands:");
    eprintln!("  folio inspect <file.pdf>");
    eprintln!("  folio redact  <in.pdf> <out.pdf> --pattern <secret> [--case-insensitive] [--scrub-all-xmp]");
    eprintln!("  folio audit   <file.pdf> --pattern <secret> [--case-insensitive]");
}
