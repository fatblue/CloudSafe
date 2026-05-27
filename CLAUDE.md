# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

CloudSafe is a local-first privacy-preserving AI assistant for sensitive document processing (legal, medical). It allows users to convert documents to Markdown, perform local PII masking, submit masked content to cloud LLMs via an embedded WebView, capture AI responses, and reverse-mask them to produce clean final results.

**Tech Stack:** Tauri 2.x (Rust backend + Web frontend), React 18 + TypeScript + Vite, Ant Design 5, Zustand, SQLite (rusqlite / tauri-plugin-sql), Microsoft Presidio (local HTTP service), Microsoft Markitdown (CLI sidecar), redact-ner + ONNX for local ML NER.

## Project Structure (Planned)

The codebase has not yet been scaffolded. The planned structure is:

```
cloudsafe/
├── src-tauri/           # Rust backend (Tauri)
│   ├── src/
│   │   ├── main.rs
│   │   ├── commands/        # Tauri command handlers
│   │   ├── sanitizer/       # Sanitizer (rule engine + ML + mapper)
│   │   │   ├── rules.rs
│   │   │   ├── ml.rs
│   │   │   ├── mapper.rs
│   │   │   └── merger.rs
│   │   ├── file_handler/    # File copy, hash, format filtering
│   │   ├── session/         # Session management
│   │   ├── result_capture/  # WebView JS injection & parse
│   │   ├── db/              # SQLite operations
│   │   └── presidio_client/ # HTTP client for Presidio REST API
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                 # React frontend
│   ├── components/
│   ├── pages/
│   ├── stores/             # Zustand stores
│   ├── hooks/
│   ├── i18n/               # react-i18next locale files
│   └── main.tsx
├── rules.yaml           # Regex rules config
├── package.json
└── vite.config.ts
```

## Key Architecture Decisions

- **Local privacy first**: No data sent to cloud unless user explicitly pastes into WebView.
- **Rust backend, TypeScript frontend**: No UI in Rust. Tauri commands bridge the two.
- **Composition over inheritance**: Backend modules decoupled via traits and message passing.
- **PII detection**: Hybrid approach — Rust regex engine (structured data: IDs, phones, emails) + local ONNX NER model via `redact-ner` (unstructured entities: names, orgs, locations). Presidio as optional sidecar for higher accuracy.
- **Reversible masking**: Stable placeholders `[CATEGORY_N]` with a global forward/reverse mapping table. Cross-file consistency via SHA-256 file hashing.
- **Multi-file session model**: All related files, mappings, and results are grouped under a Session, stored in SQLite with cascade deletion.

## Development Commands (Once Scaffolded)

```bash
# Rust backend
cargo build                     # Build the Tauri backend
cargo test                      # Run all Rust tests
cargo test sanitizer            # Run specific module tests
cargo clippy                    # Lint Rust code
cargo fmt                       # Format Rust code

# Frontend
npm install                     # Install frontend dependencies
npm run dev                     # Start Vite dev server
npm run build                   # Build frontend
npm run lint                    # ESLint frontend
npm run preview                 # Preview production build

# Full Tauri dev
cargo tauri dev                 # Start Tauri dev (backend + frontend)

# Tauri build
cargo tauri build               # Build release .msi/.dmg/.AppImage
```

## Coding Conventions

### Rust
- Use `anyhow` or custom error types for error handling; propagate with `?`.
- Document all public APIs with `///` doc comments.
- No `.unwrap()` — use `.expect("reason")` or `?`.
- Run `cargo clippy` and `cargo fmt --check` before committing.

### Frontend
- TypeScript strict mode, prefer `interface` over `type` for props.
- Internationalize all user-facing text via `react-i18next` (default: English).
- Masking highlight components must support virtual scroll for large documents.

### Testing
- Core sanitizer/mapper logic must have unit tests.
- Integration tests must cover the full pipeline: file → markdown → masking → reverse.

## Multi-Agent Development Workflow

This project uses a multi-agent workflow with OpenCode:
- **Architect Agent**: Defines module interfaces, traits, data structures, SQLite schemas, frontend-backend protocol.
- **Backend Dev Agent**: Implements Rust modules matching architect-defined traits.
- **Frontend Dev Agent**: Implements React components matching provided API types.
- **Reviewer Agent**: Runs `cargo clippy`, `cargo fmt --check`, ESLint. Blocks any PR approval. Checks for: unnecessary cloud dependencies, path traversal risks, mapping conflicts, DOM-robust JS injection, SQL injection via parameterized queries.

## External Dependencies (Sidecars)

| Service | Role | Integration |
|---------|------|-------------|
| markitdown (Python CLI) | File → Markdown conversion | `std::process::Command` sidecar |
| Presidio (Python HTTP) | PII entity recognition | `reqwest` HTTP calls |
| redact-ner + ONNX model | Local NER (pure Rust) | Direct crate integration |

## Design Documents

- `requirement.md` — Full product requirements and feature specs
- `脱敏设计方案.md` — Detailed sanitizer hybrid approach (regex + ML), placeholder mapping, and pipeline design
