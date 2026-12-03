---
type: decision
title: Native UIs are thin shells over `bloatwatch --serve`
description: macOS and Windows UIs talk to the Rust core over a JSON-lines protocol.
---

# Native UIs are thin shells over `bloatwatch --serve`

**Decision.** The Rust core does the sampling, config validation and saving, and restart/quit. The macOS (SwiftUI) and Windows (WinUI 3) apps start `bloatwatch --serve --lang en|vi` as a child process and exchange JSON lines with it: snapshots and `config_error` lines out, commands with `id` and their `result` replies back. Linux keeps the Rust tray.

**Why.** There is one implementation of the monitor and the config rules, and each shell stays small and native. Source: [the native UI change](../../docs/sdlc/changes/2026-12-03-l-native-ui-redesign.md).

**Follow it.**
- New behaviour goes into the core and the protocol first. A shell renders it and doesn't re-implement it.
- Error texts the user sees come from the core's en/vi table (`core/src/text.rs`). The CLI keeps its Vietnamese texts (`Msg::cli_text`).
- Under `--serve`, stdin and stdout are the protocol. Anything the core starts gets null stdio, and the core exits when stdin closes.
