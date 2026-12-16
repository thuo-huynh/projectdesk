# Domain and storage live in a plain Rust crate, not in src-tauri

All domain rules, storage (SQLite, migrations, seed) and later the Excel sync live in `crates/core` (`projectdesk-core`), which has no Tauri dependency. `src-tauri` only turns core functions into commands and owns app paths. This keeps the logic testable with `cargo test` on any machine, without webview libraries, and keeps the command layer too thin to need its own tests. Do not move logic into commands "for convenience".
