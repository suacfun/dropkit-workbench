# Phase 3 • Documents and file operations

Rechecked Phase 2 with cargo test --workspace -- --include-ignored, npm run check and npm test. The Windows machine passed 14 Rust tests including the opt-in media run. No Git changes were present at the start of Phase 3.

Implemented PDF and file actions in pdf.rs, files.rs, documents.tsx and the registry. PDF merge materializes inherited page resources and boxes before renumbering objects. Split, extraction and reordering keep content streams. Rotation preserves the page tree. Input credentials travel separately from serializable plans and snapshots. Acknowledgment is required for plaintext export or signed copies.

File comparison groups sizes, filters on the first and last blocks, then compares full BLAKE3 and bytes. It never deletes. Copy-based rename and classification stage and verify data, with live Rust previews. In-place rename requires native confirmation, a single directory, a journal beside the files and two no-replace move passes. Rollback runs in reverse on failure. Recovery after a power loss is manual. Hashing supports SHA-256, SHA-512, BLAKE3 and legacy MD5.

Executed cargo test -p dropkit-engine --test files --test documents --no-fail-fast. All six tests passed including signatures, encrypted inputs, page text, page order, invalid files, cyclic renames, read-only files, duplicate false positives and known digests. A readonly attribute test does not cover every ACL scenario. npm run check and the debug build passed. The original native desktop test and a new Playwright test with a generated two-page PDF passed. The new test split the file, verified a renamed copy byte-for-byte and inspected a checksum.

Limitations include document-level forms, bookmarks, tags, encrypted output and cross-page links. Extracting pages is unsuitable for redaction. Full-document signatures are not preserved. Check the output before sharing. Existing files are protected even when a file operation is only partially committed. Next, exercise scheduling under pressure, persistence and workflow compatibility.
