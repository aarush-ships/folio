# ADR-001: Equal-Length In-Place Byte Excision & Fail-Closed Audit Invariant

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Many consumer PDF tools "redact" text by overlaying an opaque black rectangle (`re f`) on top of existing `Tj`/`TJ` text operators. The original secret bytes remain untouched inside the content stream, Info dictionary, or embedded XMP packet, allowing trivial extraction via copy-paste or `strings`.

Rewriting an entire PDF object graph and rebuilding `xref` tables from scratch introduces high parser complexity and risk of corrupting unrelated pages, fonts, or graphics state—especially inside a zero-dependency (`std`-only) Rust crate targeting 4 GB RAM workstations and tiny WASM bundles.

## Decision

1. **Equal-Length In-Place Substitution:** Every matched secret byte span inside `Tj`/`TJ` literal strings, Info dictionary string values, and XMP packets is overwritten in-place with equal-length ASCII space bytes (`0x20`), or repeating `20` ASCII nibble pairs inside `<...>` hex strings.
2. **Exact Offset & Length Preservation:** Because `output.len() == input.len()` and no bytes are inserted or deleted, every `xref` byte offset and every stream `/Length` integer remains 100% valid without rewriting the `xref` table.
3. **Mandatory Fail-Closed Audit:** Immediately after excision, `audit_document()` re-scans the entire output buffer across raw bytes, decoded `Tj`/`TJ` streams (including concatenated kerning arrays), and Info metadata. If `remaining > 0`, `redact_document()` returns `Err(FolioError::AuditFailed { remaining })` and refuses to emit a passing result.
4. **Fail-Closed Filter & Encryption Gates:** Any `/Encrypt`, `/ObjStm`, or stream `/Filter` (e.g., `/FlateDecode`) immediately returns `Err(FolioError::EncryptedDocument)` or `Err(FolioError::UnsupportedFilter)` rather than silently skipping compressed streams.

## Consequences

- **Positive:** Zero external dependencies, deterministic byte-verifiable output, zero `xref` corruption risk, and honest failure modes.
- **Trade-off:** Compressed streams (`/FlateDecode`) are rejected in v1 and deferred to v2 (where inflate -> excise -> deflate + `/Length`/`xref` update will be introduced).
