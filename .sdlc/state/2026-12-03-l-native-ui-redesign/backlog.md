# Backlog: 2026-12-03-l-native-ui-redesign

Record: `docs/sdlc/changes/2026-12-03-l-native-ui-redesign.md` · Branch: `2026-12-03-l-native-ui-redesign` · Each slice gets a short `plan-B<n>.md` when it starts and ends as one commit on the branch.

| ID | Slice | FRs | ACs | Deps | Size | Status |
|---|---|---|---|---|---|---|
| B1 | Core workspace and `bloatwatch --serve` JSON-lines protocol (snapshots, commands, save_config, exit on stdin close), Constitution v1.1.0, monorepo config | — | 1, 2, 3, 4 | — | M | in progress |
| B2 | macOS SwiftUI menu bar app: panel, confirmations, Settings, notifications, login item, en/vi strings, .app bundling | — | 5, 6, 7, 8, 11, 12 | B1 | M | todo |
| B3 | Windows WinUI 3 app: tray flyout, Settings, toasts, startup task, en/vi strings, windows-latest CI build | — | 8, 9, 11, 12 | B1 | M | todo |
| B4 | Linux tray menu refresh: level/RAM/CPU rows, Settings… opens config, en/vi string table | — | 10, 12 | B1 | S | todo |
