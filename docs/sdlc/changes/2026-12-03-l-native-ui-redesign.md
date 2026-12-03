# Native UI redesign: SwiftUI on macOS, WinUI 3 on Windows, tray on Linux

## Why

**Request (verbatim):** "start redesign, give users better UIUX, I want native swift on macos, winui on windows and choose default for linux"

Today every platform gets the same generic tray menu from `tray-icon`: one submenu per app holding a text label, Restart and Quit, plus "Mở config…" to hand-edit TOML. It works, but it's a text menu. You can't see the numbers at a glance, compare apps, add an app without finding its exe path and editing TOML, or act on an alert. The user wants each OS to feel native: SwiftUI on macOS, WinUI 3 on Windows, and a default I choose for Linux.

Who it serves: the PRD's desktop users who keep Teams, Slack, Chrome and similar apps open all day (`docs/sdlc/prd.md` § Users). What changes for them:
- a real panel with per-app RAM bars, levels and one-click actions (with confirmation);
- a settings window instead of TOML;
- alerts with a Restart button;
- launch at login.

**The user's words:** the request above. In the approval dialog the user chose: the helper process with JSON for the architecture; amending Constitution IV to v1.1.0; the UI localized in both English and Vietnamese; and approved the plan.

## Decisions

| Decision | Ruled out | Why |
|---|---|---|
| **Architecture: a shared Rust core plus native shells that talk to it over a JSON-lines pipe** (`bloatwatch --serve`)  | (b) UniFFI or C-ABI bindings linked into each app; (c) rewriting the logic in Swift and in C# | (a) keeps one tested implementation of sampling, grouping and restart (Constitution II, III). It needs no FFI toolchain: Swift and C# just spawn a process and read lines, and only one small crate (`serde_json`) is added. (b) runs in-process, but Swift needs an xcframework and generated bindings, and C# needs the third-party `uniffi-bindgen-cs`. Both builds are fragile without Xcode, which this machine doesn't have (Command Line Tools only). (c) means three copies of the logic to keep in sync. |
| **Linux default: keep the existing Rust `tray-icon` app (AppIndicator + GTK menu)**, with a better menu layout  | GTK4/libadwaita window app; Qt | Tray popovers aren't portable on Linux. GNOME has no tray without an extension, and AppIndicator is the de-facto standard that KDE, Cinnamon, XFCE and Ubuntu's GNOME all show. It already works and is tested, and a new GUI toolkit would add weight and a second Linux UI to maintain. |
| Repo layout: a Cargo workspace (`core/` lib + root `bloatwatch` bin) plus `macos/` (SwiftPM) and `windows/` (WinUI 3 .NET project), recorded as `packages` in `.sdlc/config.json` | Separate repos | One protocol, versioned together; one PR changes the core and its shells. |
| macOS shell: SwiftUI `MenuBarExtra` (window style) popover plus a `Settings` scene, built with SwiftPM, with the `.app` assembled by a script that bundles the core binary as a helper | An Xcode project | It builds with the Command Line Tools here and in CI (`swift build`). |
| Windows shell: WinUI 3 (Windows App SDK, framework-dependent), a tray icon via `H.NotifyIcon.WinUI` opening a flyout window, a Settings window with `NavigationView`, and toasts with a Restart action | WPF or WinForms; self-contained deployment | WinUI 3 is what was asked for. Framework-dependent keeps the app a few MB instead of ~60 MB. **It can't be built on this Mac (no .NET or Windows): it's built in a `windows-latest` CI job and checked by hand on Windows.** |
| The core owns the config file: shells send `save_config` and the core writes TOML | Shells writing TOML themselves | One reader and writer, validated by the same code that loads it. Trade-off: hand-written comments in `config.toml` are lost the first time Settings saves (said in the README). |
| Alerts with a Restart button act only when the user clicks it, and Restart and Quit in the panel ask for confirmation | One-click with no confirmation; auto-restart | Constitution I. |
| **Constitution IV amended to v1.1.0:** the < 2 MB budget applies to the core binary. A native shell SHOULD stay under 10 MB (framework-dependent on Windows), and still no webview  | Keep IV as is (WinUI 3 can't meet 2 MB) | The rule was written for the single Rust binary. A WinUI app plus the App SDK runtime can't meet it, and a self-contained build is about 60 MB. |
| **UI language: localized English and Vietnamese from the start**, following the OS language and falling back to English (the user chose this over English-only) | English only; Vietnamese only | The user's choice. Each shell keeps one string table per language (macOS `Localizable.xcstrings`, Windows `.resw`, Linux a Rust `match` table), and a test fails when a key is missing in either. |
| Work in 4 parts (backlog): B1 core + `--serve` protocol + workspace; B2 macOS app; B3 Windows app; B4 Linux menu refresh | One part | Each part fits a session and ships on its own, and B2–B4 depend only on B1's protocol. |

**Design (data flow).** The shell starts `bloatwatch --serve` as a child process.
- **Core to shell:** every `interval_secs` the core writes one line, `{"type":"snapshot","apps":[{"name","running","mem_bytes","cpu_pct","processes","level","warn_mb","alert_mb"}],"heaviest":idx}`.
- **Shell to core:** the shell writes `{"cmd":"restart"|"quit","app":"<name>","id":n}`, `{"cmd":"reload"}`, `{"cmd":"get_config"}`, `{"cmd":"save_config","config":{…},"id":n}` and `{"cmd":"running_processes"}` (for "add app"). Each command gets a `{"type":"result","id":n,"ok":bool,"error":?}` reply.
- **Lifecycle:** the core exits when stdin closes, so it never outlives its shell. Alerts stay the shell's job: it watches `level` transitions in snapshots, so notifications are native.
- **CLI:** `--print`, `--restart` and `--quit` keep working.

**Panel (macOS and Windows), proposed:**
- Header: the heaviest app with its level colour.
- One row per running app: name, RAM with a bar coloured by level and scaled to its alert threshold, CPU %, process count, and Restart and Quit buttons (each asks for confirmation, then shows "Restarting…" and the result inline).
- "Not running (n)" collapsed.
- Footer: Settings…, Quit bloatwatch.

**Settings:**
- General: sampling interval, warn and alert thresholds, launch at login (macOS `SMAppService`, Windows startup task).
- Apps: list; add from running processes (picks the exe path to use as the pattern) or by hand; edit patterns, thresholds and the launch command; remove.

**Proposals not asked for:** none. The RAM sparkline, meeting indicator, auto-detecting Electron apps and installers stay on the roadmap.

## Acceptance criteria

- **AC-001** Given a config with apps, when `bloatwatch --serve` runs, then it writes one JSON snapshot line per interval listing every configured app with name, running, mem_bytes, cpu_pct, processes, level and thresholds.
- **AC-002** Given `--serve` is running, when stdin receives a malformed line or an unknown command, then it replies `{"type":"result","ok":false,…}` and keeps running.
- **AC-003** Given `--serve` is running, when it receives `save_config` with a valid config, then the config file is rewritten and loads back equal to what was sent; with an invalid config (empty name, no patterns, alert below warn) it replies with an error and the file is unchanged.
- **AC-004** Given `--serve` is running, when its stdin closes, then the process exits within one interval.
- **AC-005** macOS: given snapshots from the core, the menu bar item shows the heaviest app's RAM and level colour, and the panel lists running apps sorted by RAM with RAM, CPU, process count and level.
- **AC-006** macOS: Restart or Quit in the panel sends the command only after the user confirms, and shows the result in the row.
- **AC-007** macOS: Settings saves edited thresholds, interval and apps through `save_config`, and shows the core's error when it rejects them.
- **AC-008** macOS and Windows: an app crossing into Alert posts one notification per crossing, with a Restart action that asks nothing further (the click is the request).
- **AC-009** Windows: the WinUI tray flyout and Settings window meet AC-005 to AC-007 on Windows.
- **AC-010** Linux: the tray menu shows each running app's level, RAM and CPU in its row, with Restart and Quit, and "Settings…" opens the config file (no settings GUI on Linux).
- **AC-011** macOS and Windows: the launch-at-login toggle in Settings registers or unregisters the app with the OS.
- **AC-012** Every UI string exists in both English and Vietnamese on each platform, and the UI follows the OS language, falling back to English for any other.

## Acceptance tests

| AC | Test | Run |
|---|---|---|
| AC-001 | core/src/serve.rs › serve::tests::snapshot_lists_every_configured_app | `cargo test -p bloatwatch-core serve::tests::snapshot_lists_every_configured_app -- --exact` |
| AC-002 | core/src/serve.rs › serve::tests::bad_command_gets_error_reply_and_loop_continues | `cargo test -p bloatwatch-core serve::tests::bad_command_gets_error_reply_and_loop_continues -- --exact` |
| AC-003 | core/src/serve.rs › serve::tests::save_config_round_trips_and_rejects_invalid | `cargo test -p bloatwatch-core serve::tests::save_config_round_trips_and_rejects_invalid -- --exact` |
| AC-004 | tests/serve_cli.rs › serve_exits_when_stdin_closes | `cargo test --test serve_cli serve_exits_when_stdin_closes -- --exact` |
| AC-005 | macos/Tests/BloatwatchTests/PanelModelTests.swift › PanelModelTests.testHeaviestAppAndSortedRows | `swift test --package-path macos --filter PanelModelTests.testHeaviestAppAndSortedRows` |
| AC-006 | macos/Tests/BloatwatchTests/PanelModelTests.swift › PanelModelTests.testRestartNeedsConfirmation | `swift test --package-path macos --filter PanelModelTests.testRestartNeedsConfirmation` |
| AC-007 | macos/Tests/BloatwatchTests/SettingsModelTests.swift › SettingsModelTests.testSaveShowsCoreError | `swift test --package-path macos --filter SettingsModelTests.testSaveShowsCoreError` |
| AC-008 | manual | notifications need a signed, running app and the OS notification centre; checked by hand on macOS (B2) and Windows (B3) |
| AC-009 | windows/Bloatwatch.Tests/PanelViewModelTests.cs › PanelViewModelTests.HeaviestAppAndSortedRows | `dotnet test windows/Bloatwatch.Tests` |
| AC-010 | src/linux_menu.rs › linux_menu::tests::row_label_shows_level_ram_cpu | `cargo test --bin bloatwatch linux_menu::tests::row_label_shows_level_ram_cpu -- --exact | grep "test result: ok. 1 passed"` |
| AC-012 | src/linux_menu.rs › linux_menu::tests::every_key_has_en_and_vi | `cargo test --bin bloatwatch linux_menu::tests::every_key_has_en_and_vi -- --exact | grep "test result: ok. 1 passed"` |
| AC-012 | macos/Tests/BloatwatchTests/LocalizationTests.swift › LocalizationTests.testEveryKeyHasEnglishAndVietnamese | `swift test --package-path macos --filter LocalizationTests` |
| AC-012 | windows/Bloatwatch.Tests/LocalizationTests.cs › LocalizationTests.EveryKeyHasEnglishAndVietnamese | `dotnet test windows/Bloatwatch.Tests --filter LocalizationTests` |
| AC-011 | manual | OS login-item registration can't run in a unit test; checked by hand on macOS and Windows |

## Definition of Done

- [x] README updated where user-visible behaviour, config keys or CLI flags changed — the "Giao diện" section, `--serve --lang`, the `.bak` backup, duplicate names
- [x] config.example.toml and default_config updated when a config key is added or changed — n/a: no config key added or changed
- [x] Release build run by hand on the developer's OS, tray or --print output checked — `cargo build --release` on macOS, `--print` lists Microsoft Teams at 1.4 GB; the macOS app bundle was run and its panel checked by screenshot
- [x] README roadmap checkbox ticked when a roadmap item ships — n/a: no roadmap item ships (packaging and autostart-in-menu stay open)

## Must never break

- `bloatwatch --print`, `--restart <name>` and `--quit <name>` behave as today.
- An existing `config.toml` keeps loading unchanged (Constitution VI); new keys are optional.
- No app is quit or killed without a user click (Constitution I).
- Sampling numbers (grouping, memory, level) match today's for the same processes: the monitor tests stay green.

## Failure modes

- The shell crashes or is force-quit → the core sees stdin close and exits (AC-004); no orphan helper.
- The core crashes or its binary is missing → the shell shows "Monitor stopped" with Retry, never a frozen panel (covered by AC-005's model test: no snapshot means a stopped state).
- A malformed or hostile line on the pipe → an error reply, no crash, and no shell execution from command fields (AC-002). Launch commands still come only from the user's own config, as today.
- A crash mid-write of `config.toml` → the core writes to a temp file and renames it (AC-003's test checks the file is unchanged on error).
- Two shells or two cores running → each core is independent and read-only except the user-triggered actions; acceptable, not guarded.

## Out of scope

- Installers, code signing, notarization, auto-update (roadmap: packaging).
- RAM sparkline, meeting indicator, auto-detecting Electron apps, opt-in auto-restart (roadmap).
- A settings GUI on Linux.
- Languages other than English and Vietnamese.
- Running `rustfmt` over the existing code.

## Review

**What fired.** Code review, because the track is L, the change adds to the public surface (`--serve`, `--lang`, a protocol) and the diff is large. Security review didn't fire: no auth, secrets or PII, and launch commands still come only from the user's own config. UI review didn't fire: no `areas.ui` is configured. Every round used `sdlc:code-reviewer` (opus).

**Verdicts.**
- Round 1, full review: FAIL on H1–H5, M1–M10 and L1–L8.
- Round 2, closing check: FAIL on R2-H1 and R2-H2. That reached the review round cap; the user chose to fix and check again.
- Round 3: PASS, with no high or medium findings.

**High findings and their fixes.**
- **H1.** A broken config.toml loaded as the defaults, and the first save from Settings overwrote it. Fix: the core now reports `config_error` (on the panel banner and in Settings on both platforms) and keeps the file as `config.toml.bak` before the first save.
- **R2-H1.** Same problem for a file that exists but can't be read as text. Fix: `load_or_create` treats only a missing file as the defaults; any other read error goes the same way as H1. Tested with a Latin-1 file, whose backup is byte-identical.
- **H2.** A non-UTF-8 line on stdin ended the serve loop. Fix: lines are read as bytes, and a bad line gets a `NotUtf8` error reply. Tested through the binary.
- **H3.** config.toml wasn't written atomically. Fix: a per-process temp file, `sync_all`, rename, then a directory fsync. A symlinked config stays a symlink. Round 2's M1 extended this: the `.bak` is synced before config.toml is replaced.
- **H4.** Core error texts came in one language only. Fix, the user's decision: the shells run `--serve --lang en|vi` and the core uses one en/vi table (`core/src/text.rs`).
- **R2-H2.** A failed reopen showed the raw OS error. Fix: launch failures now name the app in English or Vietnamese. The CLI keeps its old `<exe>: <OS error>` text (user decision, tested).
- **H5.** The WinUI app had never been compiled. Fix: `.github/workflows/windows.yml` builds the core, runs the view-model tests and builds the WinUI app on windows-latest. The latest run passed (47042708956).

**Bugs fixed in the same rounds.**
- Round 1: M1–M10 (double actions, a fresh sample after save, the OS language on Windows, the Settings load error with Retry, closing or Alt+F4 on the flyout, tray menu commands, a missing style, duplicate app names, SIGPIPE, the tray-click debounce), L1, L3, L4, L6, L7, F1 and F2.
- Round 2: M2 (a test that depended on the OS language), M3 (reopened apps get null stdio, so they can't write into the protocol), M4 (the Windows banner now has its own row instead of covering Settings), plus fix-in-passing items FP1 and FP2.

**Tickets** (not bugs in this change's code paths, or hardening the brief didn't ask for):
- L2: AC-004 can take longer than one interval while a restart runs.
- L5: a Windows toast's Restart does nothing when the app wasn't running.
- L8: the serve loop's action path has no test.
- R2-M5: the `config_error` detail is the raw toml or io text.
- R2-L1: the panel banner stays up after a backup save.
- R2-L2: on Windows, a stale draft can hide a later load error.
- R2-L3: a failed directory fsync after the rename reports "not saved".
- R2-L4: the Rust tray on macOS reads `AppleLocale`, not `AppleLanguages`.
- R2-L5: the busy set is keyed by name.
- R3-L1: a config.toml the user can't read gets a "can't write .bak" message.
- R3-L2: on Windows, a reopened app may inherit the core's pipe handles.
- R3-L3: an 8 px gap above Windows Settings while the banner is closed.

**Drift.** Every file outside the plan is in Deviations: the review-round fix lists, the AC table edits the user accepted at the trust anchor, the AC-012 red step taken with `text()` stubbed, and the `test-change` records for `core/src/serve.rs`, each re-proved with `verify.py red --at 4d4b3ac`.

**Manual checks still open.**
- AC-008 (toast actions) and AC-011 (launch at sign-in) need a check by hand on Windows and macOS.
- The macOS Settings window was only checked by reading the code. The menu bar panel was checked by screenshot.
- The WinUI flyout and Settings are compiled by CI but untested by hand, including M6 and M10 from round 1.

**Lessons filed.**
- [knowledge/decisions/native-shells-over-serve.md](../../../knowledge/decisions/native-shells-over-serve.md)
- [knowledge/gotchas/macos-swift-with-command-line-tools.md](../../../knowledge/gotchas/macos-swift-with-command-line-tools.md)
- [knowledge/gotchas/cargo-test-filter-exits-zero.md](../../../knowledge/gotchas/cargo-test-filter-exits-zero.md)
- [knowledge/gotchas/winui-unpackaged-build.md](../../../knowledge/gotchas/winui-unpackaged-build.md)
- Seven lines in [docs/sdlc/recurring-defects.md](../recurring-defects.md)
