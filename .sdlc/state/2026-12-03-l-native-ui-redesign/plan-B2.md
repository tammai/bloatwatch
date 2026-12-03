# Part plan: Native UI redesign B2 — macOS SwiftUI menu bar app

**Record:** the feature's change file (`scaffold.py paths <feature>` → `change`) · **Backlog:** [backlog.md](backlog.md)

The machine has the Command Line Tools only: no XCTest, so the tests use Swift Testing (`import Testing`), which ships
with the toolchain. `swift test --filter PanelModelTests.testX` selects them the same way.

## Tasks

1. **Protocol client and panel model** — AC-005, AC-006, AC-008
   - Files: `macos/Package.swift`, `macos/Sources/Bloatwatch/Protocol.swift`, `macos/Sources/Bloatwatch/CoreConnection.swift`, `macos/Sources/Bloatwatch/PanelModel.swift`, `macos/Tests/BloatwatchTests/PanelModelTests.swift`
   - Test first: `testHeaviestAppAndSortedRows` (snapshot → menu title, heaviest, rows sorted by RAM, not-running list; core exit → stopped), `testRestartNeedsConfirmation` (nothing is sent until confirm; the reply shows in the row), `testAlertCrossingNotifiesOnce`
   - Then: Codable mirror of the `--serve` lines, a transport protocol (real one spawns `bloatwatch --serve`), replies matched by `id`.
2. **Settings model** — AC-007, AC-011
   - Files: `macos/Sources/Bloatwatch/SettingsModel.swift`, `macos/Sources/Bloatwatch/LoginItem.swift`, `macos/Tests/BloatwatchTests/SettingsModelTests.swift`
   - Test first: `testSaveShowsCoreError` (core's rejection shown, draft kept; success clears it), pattern suggestion from a running exe path
   - Then: draft config edited in Settings, saved through `save_config`; login item via `SMAppService.mainApp`.
3. **Views, notifications, strings** — AC-005–AC-008, AC-012
   - Files: `macos/Sources/Bloatwatch/BloatwatchApp.swift`, `macos/Sources/Bloatwatch/PanelView.swift`, `macos/Sources/Bloatwatch/SettingsView.swift`, `macos/Sources/Bloatwatch/Notifier.swift`, `macos/Sources/Bloatwatch/L10n.swift`, `macos/Sources/Bloatwatch/Resources/en.lproj/Localizable.strings`, `macos/Sources/Bloatwatch/Resources/vi.lproj/Localizable.strings`, `macos/Tests/BloatwatchTests/LocalizationTests.swift`
   - Test first: every `L` key in both tables with matching format specifiers; OS language resolution (vi → vi, fr → en)
   - Then: `MenuBarExtra` window panel with inline confirmation, `Settings` scene (General, Apps), `UNUserNotificationCenter` alerts with a Restart action.
4. **App bundle** — AC-008, AC-011 (manual checks need the .app)
   - Files: `macos/scripts/bundle.sh`, `.gitignore`
   - Then: release core + `swift build -c release`, assembled into `macos/build/Bloatwatch.app` (LSUIElement, en/vi), core at `Contents/Resources/bloatwatch`, ad-hoc signed.

## Public Surface

- env `BLOATWATCH_CORE` — AC-005
