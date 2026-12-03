# 2026-12-03-l-native-ui-redesign
Status: done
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
Verified: 07bfec6 tree b228fbc442846464b87ab81248c42f39e18165a4
Slice: B4   Slice base: e3188c6   Slice gates: none
Current: Stage 4 – Ship

## Stages
- [x] 1 Define   — the change file, the plan sections below
- [x] 2 Build
- [x] 3 Review   — the change file's ## Review
- [ ] 4 Ship     — PR: (Learn: knowledge, recurring-defects.md)

## How the build runs
parts in fresh sessions: B1 core+protocol, B2 macOS, B3 Windows, B4 Linux

## Handoff
- No Xcode on the dev Mac (CLT only): build macOS with SwiftPM; no .NET: WinUI builds only in a windows-latest CI job
- Current tray/menu logic: src/main.rs:44-185 (Linux UI, B4); actions moved to core/src/control.rs
- B1 done: protocol in core/src/serve.rs (module doc lists the commands). Shells spawn `bloatwatch --serve`; BLOATWATCH_CONFIG overrides the config path. Snapshot apps are in config order; `heaviest` is an index or null. A `{"type":"config_error"}` line may come first when config.toml is broken (the core then serves defaults; don't save over the user's file without saying so)
- Results arrive asynchronously: restart/quit replies come after the action finishes (up to ~10 s); match replies by `id`
- Commands now use --workspace (test, clippy); the core crate is `bloatwatch-core`
- B2 done: macos/ SwiftPM package; `macos/scripts/bundle.sh` builds macos/build/Bloatwatch.app (needs `~/.cargo/bin` on PATH; the agent shell lacks it). Model shape to mirror in C#: CoreConnection (ids, pending replies, fails them all on core exit) → PanelModel (rows sorted by RAM, inline confirm via `pending`, row status, alert on a crossing into Alert only) and SettingsModel (draft vs original, core's save error shown, AppSuggestion turns an exe path into `Name.app/` or the full path)
- Swift tests use Swift Testing (no XCTest with CLT); Package.swift loads the Testing macro library in-process under CLT, since the plugin server flakes. `@State` doesn't compile with CLT (SwiftUI macro plugin missing): views use `LocalState`
- AC-012 now has a macOS row too and is checked at B4 (its Linux row's file); B3 adds the Windows strings and could add a third row
- Manual checks still open for Review: AC-008 notifications, AC-011 login item, the Settings window look (only the panel was seen running)
- B3 done: windows/Bloatwatch.Core (portable net8.0: protocol, view models, .resw reader) is tested on this Mac with the .NET 8 SDK in `~/.dotnet` (put it on PATH for `dotnet test windows/Bloatwatch.Tests`). The WinUI project (windows/Bloatwatch) has NEVER been compiled: the user chose no push, so the first push runs windows.yml and may report XAML or API errors to fix before Review. Not handled: a toast clicked while the app isn't running only starts the app; login item is the HKCU Run key
- AC-012 now has macOS and Windows rows; both pass; all three run at B4 once src/linux_menu.rs exists
- B4 done: src/linux_menu.rs holds the en/vi table (locale from LANGUAGE/LC_ALL/LC_MESSAGES/LANG) and row labels; the Rust tray uses it on every OS it runs on. README has a "Giao diện" section. The Linux AC rows pipe `cargo test` into grep, since a filter matching nothing exits 0
- Feature close next: every part done. Review over the whole branch (Base 4d4b3ac). Open before Ship: windows.yml has never run (no push yet), so the WinUI project is uncompiled; hand checks AC-008, AC-011, the macOS Settings window and the Windows UI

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
- dependency `serde_json` (dev, binary crate) — review round 1 (tests/serve_input.rs)
- command `--serve --lang en|vi` — review round 1, H4 (user decision)
- protocol commands `reload`, `running_processes` — AC-002, AC-006
- protocol field `config_error` on the `get_config` reply and a `config_error` line — review round 1, H1
- protocol field `backup` on the `save_config` reply, file `config.toml.bak` — review round 1, H1
- env `BLOATWATCH_CORE` (shells: path to the core binary) — AC-001

## Test lock
- `core/src/serve.rs` sha256:23bc5a8e20b353ddc1d6adc9a06a3c3bb25d6b7156d02e284965b37d84826b09
- `macos/Tests/BloatwatchTests/LocalizationTests.swift` sha256:abe98b2782995f0193c8298b8ae6c98e707d4a4e8db732176e3b9a516c58d677
- `macos/Tests/BloatwatchTests/PanelModelTests.swift` sha256:4f49fc458973f08aaf9ed16541f7d20d441b811eb0bb9f5597f5889b16dff6b5
- `macos/Tests/BloatwatchTests/SettingsModelTests.swift` sha256:47e706818f50ed99cb666f1aef70e62d1c0eaab771af4635f1733ea6396108b7
- `src/linux_menu.rs` sha256:b41594d5fdb426ed9d04f6c87ae16b9a48f1158e547e5a3dcc828121039bbe76
- `tests/serve_cli.rs` sha256:7cbf569dfeb965bfb9ed2638296c3bf888f6b43a1f3b3b2308ac760eaa4665c3
- `windows/Bloatwatch.Tests/LocalizationTests.cs` sha256:56f69cb0619286eee941336b6644351e4d03ffa8969bc85c1b1d722b8285b090
- `windows/Bloatwatch.Tests/PanelViewModelTests.cs` sha256:f01edfac6ce1f430e24587672b80d65524d4ec5a37cbf614414a8a73cc05b1be

## Gate log
- 2026-12-03 Stage 1: pass — plan approved by the user (architecture: helper process + JSON; Constitution IV amend; en+vi localized)
- 2026-12-03 B3: user chose to install the .NET 8 SDK into ~/.dotnet and test the view models locally; nothing pushed, so the WinUI project itself isn't compiled until a push runs windows.yml
- 2026-12-03 B3: user approved committing .github/workflows/windows.yml
- 2026-12-03 Stage 2: pass
- 2026-12-03 review: ran code (L, Public Surface not none, large diff), self-chosen: L; security and UI rows didn't fire (risk low, no areas.sensitive/ui configured, launch commands come only from the user's own config)
- 2026-12-03 review r1: user chose H4 fix = core takes --lang; H5 = push the branch so windows.yml builds the WinUI app
- 2026-12-03 Stage 2: pass
- 2026-12-03 Review cap: user chose fix and re-review (round 3) for R2-H1, R2-H2 plus R2-M1..M4; R2-M5 and lows ticketed. CLI launch-failure text stays as is.
- 2026-12-03 Stage 2: pass
- 2026-12-03 Stage 3: pass

## Deviations
- 2026-12-03 test-change core/src/serve.rs What: the Chrome fixture gets alert_mb 6000. Why: warn 3000 with the inherited alert 2500 is itself an invalid config, which save_config correctly rejects; same values as config.example.toml
- 2026-12-03 src/icon.rs What: import Level from bloatwatch_core::monitor. Why: monitor.rs moved into the core crate. Effect: none beyond the import path
- 2026-12-03 .claude/settings.json What: allowlist the --workspace test and clippy commands. Why: the workspace commands replaced cargo test and cargo clippy in .sdlc/config.json, since plain cargo test skips the core crate. Effect: no permission prompts for the new commands
- 2026-12-03 macOS sources macos/Sources/Bloatwatch/BloatwatchApp.swift macos/Sources/Bloatwatch/CoreConnection.swift macos/Sources/Bloatwatch/L10n.swift macos/Sources/Bloatwatch/LoginItem.swift macos/Sources/Bloatwatch/Notifier.swift macos/Sources/Bloatwatch/PanelModel.swift macos/Sources/Bloatwatch/PanelView.swift macos/Sources/Bloatwatch/Protocol.swift macos/Sources/Bloatwatch/SettingsModel.swift macos/Sources/Bloatwatch/SettingsView.swift What: the files task 2's macos/Sources/Bloatwatch/*.swift glob stands for, named one by one. Why: drift matches exact paths, not globs. Effect: none; the list is plan-B2.md's
- 2026-12-03 strings macos/Sources/Bloatwatch/Resources/en.lproj/Localizable.strings macos/Sources/Bloatwatch/Resources/vi.lproj/Localizable.strings What: .strings tables per language instead of one Localizable.xcstrings. Why: the Command Line Tools' swift build doesn't compile .xcstrings, and the .app copies the lproj folders. Effect: same en/vi lookup with OS-language fallback; L10n.swift's L enum names every key
- 2026-12-03 tests macos/Tests/BloatwatchTests/LocalizationTests.swift What: macOS test for AC-012 (every key in en and vi, matching format specifiers, OS language with English fallback), added as a second AC-012 row in the change file. Why: AC-012's only row was the Linux one; the Swift tests use Swift Testing, not XCTest, which the Command Line Tools lack. Effect: AC-012 moves out of B2's backlog row and is checked with B4, when the Linux row's file exists; B2 runs it by hand
- 2026-12-03 .gitignore What: ignore /macos/.build and /macos/build. Why: SwiftPM's build folder and bundle.sh's output. Effect: none on the Rust build
- 2026-12-03 task 3 What: Windows files not touched yet. Why: they are B3's; task 3 shares AC-008, AC-011 and AC-012 with B2, so drift expects them now. Effect: none, B3 writes them
- 2026-12-03 macos/Sources/Bloatwatch/PanelView.swift What: view-local state through a small LocalState ObservableObject instead of @State. Why: @State is a macro in the macOS 27 SDK and the Command Line Tools ship no SwiftUI macro plugin, so @State doesn't compile here. Effect: same behaviour
- 2026-12-03 windows core windows/Bloatwatch.Core/Bloatwatch.Core.csproj windows/Bloatwatch.Core/Protocol.cs windows/Bloatwatch.Core/CoreConnection.cs windows/Bloatwatch.Core/PanelViewModel.cs windows/Bloatwatch.Core/SettingsViewModel.cs windows/Bloatwatch.Core/Strings.cs windows/Bloatwatch.Tests/Bloatwatch.Tests.csproj windows/Bloatwatch.Tests/PanelViewModelTests.cs windows/Bloatwatch.Tests/SettingsViewModelTests.cs windows/Bloatwatch.Tests/LocalizationTests.cs What: a portable net8.0 library for the protocol client, view models and strings, plus an xUnit project. Why: there is no Windows here; the user chose to install .NET locally, and only a portable library builds and tests on a Mac. Effect: the WinUI project holds views, tray, toasts and the login item only; plan-B3.md lists the files
- 2026-12-03 winui files windows/Bloatwatch/App.xaml windows/Bloatwatch/App.xaml.cs windows/Bloatwatch/FlyoutWindow.xaml windows/Bloatwatch/FlyoutWindow.xaml.cs windows/Bloatwatch/SettingsWindow.xaml windows/Bloatwatch/SettingsWindow.xaml.cs windows/Bloatwatch/Toasts.cs windows/Bloatwatch/LoginItem.cs windows/Bloatwatch/Strings/en-US/Resources.resw windows/Bloatwatch/Strings/vi-VN/Resources.resw windows/.gitignore What: the files task 3's globs stand for, plus a .gitignore for bin/obj. Why: drift matches exact paths. Effect: none
- 2026-12-03 windows/Bloatwatch/LoginItem.cs What: launch at sign-in through the HKCU Run key, not a StartupTask. Why: StartupTask needs a packaged (MSIX) app and the shell is unpackaged; packaging is out of scope. Effect: same toggle for the user
- 2026-12-03 windows/Bloatwatch/Bloatwatch.csproj What: the WinUI project is not compiled in this part. Why: it needs Windows; the user chose local .NET only and no push, so windows.yml first builds it on a push. Effect: XAML and WinUI API mistakes can surface in that first CI run; the view models it uses are tested here
- 2026-12-03 AC-009 What: the manual row became a test row (the view-model suite, dotnet test windows/Bloatwatch.Tests); AC-012 got a Windows row and left B3's backlog row like B2's. Why: verify refuses a red step on an AC with a manual row; AC-012's Linux row can't pass before B4. Effect: the WinUI look is still checked by hand on Windows
- 2026-12-03 test-change src/linux_menu.rs What: the tests are unchanged; the file also holds the code (Rust unit tests live beside it), so writing the menu text table after the red run changed its hash. Why: the plan put AC-010 and AC-012's tests in src/linux_menu.rs itself
- 2026-12-03 AC-010 AC-012 What: the Linux rows' Run pipes cargo test into grep for "test result: ok. 1 passed" and names --bin bloatwatch. Why: cargo test with a filter that matches nothing exits 0, so at Base (no linux_menu module) the test looked like it passed. Effect: the row fails unless that one test ran and passed
- 2026-12-03 test-change src/linux_menu.rs What: AC-012's red was recorded after the code, with text() stubbed to return empty strings (the state it was in at AC-010's red run), then the code restored. Why: every_key_has_en_and_vi was written and failing with AC-010's test, but AC-012 was left out of that red call; the macOS and Windows rows were written in B2 and B3 while AC-012 waited for this part
- 2026-12-03 test-change core/src/serve.rs What: review round 1 tests added (busy app, broken-config backup, fresh sample after save, --lang replies, duplicate names); the existing tests unchanged except the Lang import. Why: fixes for review findings H1, H4, M1, M2, M8 need tests in the Session's module
- 2026-12-03 test-change src/linux_menu.rs What: a fill test added; Lang now comes from the core (same from_locale API). Why: review findings L7 (one-pass fill) and M3 (OS language on macOS and Windows)
- 2026-12-03 review fixes core/src/text.rs tests/serve_input.rs macos/Tests/BloatwatchTests/ReviewFixTests.swift windows/Bloatwatch.Tests/ReviewFixTests.cs What: the core's en/vi message table and OS-language detection, plus tests for the round 1 fixes (non-UTF-8 input and --lang through the binary; one action per app, broken-config warning, --lang argument on macOS and Windows; Windows load error with Retry). Why: review round 1 (H1, H2, H4, M1, M3, M4); the user chose --lang for H4. Effect: core errors follow the UI language; the CLI keeps its Vietnamese texts
- 2026-12-03 Cargo.toml What: serde_json as a dev-dependency of the bloatwatch binary crate. Why: tests/serve_input.rs parses the protocol's replies; the core already depends on it. Effect: none on the release binary
- 2026-12-03 test-change core/src/serve.rs What: added save_after_an_unreadable_config_keeps_its_exact_bytes (a non-UTF-8 config.toml is reported and backed up byte for byte). Why: review round 2, R2-H1. Effect: no existing assertion changed.
- 2026-12-03 Review round 2 fixes. What: core/src/config.rs (load_or_create: only a missing file means the defaults), core/src/text.rs (LaunchFailed in en/vi, cli_text keeps the CLI's old launch text), core/src/control.rs (app name in launch errors; reopened apps get null stdio), core/src/serve.rs (.bak synced), src/main.rs (cli_text; doc comment order), tests/serve_input.rs (--lang en), windows/Bloatwatch/SettingsWindow.xaml (banner gets its own row). Why: R2-H1, R2-H2, R2-M1..M4, FP1, FP2; user chose fix and re-review past the cap, CLI launch text unchanged. Effect: R2-M5 and R2-L1..L5 become tickets.

## Open questions
-
