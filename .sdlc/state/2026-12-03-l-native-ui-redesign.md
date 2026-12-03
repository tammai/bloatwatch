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
Verified: 3e3b646 tree 26a5633f396483d56bc746d0aecd1b5652e6201c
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
- Current tray/menu logic: src/main.rs:44-185 (Linux UI, B4); actions moved to core/src/control.rs
- B1 done: protocol in core/src/serve.rs (module doc lists the commands). Shells spawn `bloatwatch --serve`; BLOATWATCH_CONFIG overrides the config path. Snapshot apps are in config order; `heaviest` is an index or null. A `{"type":"config_error"}` line may come first when config.toml is broken (the core then serves defaults; don't save over the user's file without saying so)
- Results arrive asynchronously: restart/quit replies come after the action finishes (up to ~10 s); match replies by `id`
- Commands now use --workspace (test, clippy); the core crate is `bloatwatch-core`
- B2 next: SwiftPM package in macos/; bundle the release `bloatwatch` binary into Contents/Resources (macos/scripts/bundle.sh)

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

## Test lock
- `core/src/serve.rs` sha256:23bc5a8e20b353ddc1d6adc9a06a3c3bb25d6b7156d02e284965b37d84826b09
- `tests/serve_cli.rs` sha256:7cbf569dfeb965bfb9ed2638296c3bf888f6b43a1f3b3b2308ac760eaa4665c3

## Gate log
- 2026-12-03 Stage 1: pass — plan approved by the user (architecture: helper process + JSON; Constitution IV amend; en+vi localized)

## Deviations
- 2026-12-03 test-change core/src/serve.rs What: the Chrome fixture gets alert_mb 6000. Why: warn 3000 with the inherited alert 2500 is itself an invalid config, which save_config correctly rejects; same values as config.example.toml
- 2026-12-03 src/icon.rs What: import Level from bloatwatch_core::monitor. Why: monitor.rs moved into the core crate. Effect: none beyond the import path
- 2026-12-03 .claude/settings.json What: allowlist the --workspace test and clippy commands. Why: the workspace commands replaced cargo test and cargo clippy in .sdlc/config.json, since plain cargo test skips the core crate. Effect: no permission prompts for the new commands

## Open questions
-
