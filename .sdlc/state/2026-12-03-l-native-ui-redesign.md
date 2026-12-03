# 2026-12-03-l-native-ui-redesign
Status: active
Process: 3
Change: docs/sdlc/changes/2026-12-03-l-native-ui-redesign.md   (this feature's record for people)
Track: L   (sized up because: several distinct parts (core protocol, macOS app, Windows app, Linux menu); approach had open choices; footprint: 30 files)
Risk: low
Top model: opus   (fable only if the user chose it)
Commands: test: `cargo test`
Started: 2026-12-03
Base: 4d4b3ac
Owner: tammai.it@gmail.com
Tool: claude-code
Slice: B1   Slice base: 4d4b3ac   Slice gates: none
Current: Stage 2 – Build

## Stages
- [x] 1 Define   — the change file, the plan sections below
- [ ] 2 Build
- [ ] 3 Review   — the change file's ## Review
- [ ] 4 Ship     — PR: (Learn: knowledge, recurring-defects.md)

## How the build runs
parts in fresh sessions: B1 core+protocol, B2 macOS, B3 Windows, B4 Linux

## Handoff
- No Xcode on the dev Mac (CLT only): build macOS with SwiftPM; no .NET: WinUI builds only in a windows-latest CI job
- Current tray/menu logic: src/main.rs:44-185; actions src/control.rs:12-48

## Tasks
1. **B1 Core workspace and --serve JSON-lines protocol** — AC-001 AC-002 AC-003 AC-004
   - Files: `Cargo.toml`, `core/Cargo.toml`, `core/src/lib.rs`, `core/src/serve.rs`, `core/src/config.rs`, `core/src/monitor.rs`, `core/src/control.rs`, `src/main.rs`, `tests/serve_cli.rs`, `.sdlc/config.json`, `docs/sdlc/constitution.md`, `src/config.rs`, `src/monitor.rs`, `src/control.rs`, `Cargo.lock`, `.github/workflows/sdlc-verify.yml`
2. **B2 macOS SwiftUI menu bar app** — AC-005 AC-006 AC-007 AC-008 AC-011 AC-012
   - Files: `macos/Package.swift`, `macos/Sources/Bloatwatch/*.swift`, `macos/Sources/Bloatwatch/Resources/*`, `macos/Tests/BloatwatchTests/*.swift`, `macos/scripts/bundle.sh`
3. **B3 Windows WinUI 3 app** — AC-008 AC-009 AC-011 AC-012
   - Files: `windows/Bloatwatch/*.cs`, `windows/Bloatwatch/Strings/**`, `windows/Bloatwatch/*.xaml`, `windows/Bloatwatch/Bloatwatch.csproj`, `.github/workflows/windows.yml`
4. **B4 Linux tray menu refresh** — AC-010 AC-012
   - Files: `src/linux_menu.rs`, `src/main.rs`, `README.md`

## Public Surface
- command `--serve` — AC-001
- dependency `serde_json` — AC-001

## Gate log
- 2026-12-03 Stage 1: pass — plan approved by the user (architecture: helper process + JSON; Constitution IV amend; en+vi localized)

## Deviations
-

## Open questions
-
