<!--
Sync report
Version: 1.0.0 → 1.1.0 (IV reworded for native UI shells: the 2 MB budget applies to the core binary; shells get
  their own 10 MB budget). MINOR: guidance materially expanded, nothing removed.
Previous: (none) → 1.0.0 (first ratification)
Principles added: I. User Stays in Control, II. Cross-Platform Parity, III. Test the Logic, IV. Small and Cheap,
  V. Simplicity (sdlc default), VI. Lean Dependencies
Removed: none. VII. Release dropped (no deploy target recorded).
Follow-ups: baseline lists 3 clippy lints; fixing them is its own S-track change.
-->
# bloatwatch Constitution

## Core Principles

### I. User Stays in Control
bloatwatch MUST NOT quit, kill or restart another app unless the user asked for it (a menu click or a CLI command). Any automatic action MUST be opt-in in the config and off by default. A restart MUST try a graceful quit before a hard kill.

Rationale: killing an app behind the user's back (mid-meeting, unsaved work) is the one harm this tool can do; the PRD's only non-goal.

### II. Cross-Platform Parity
A user-facing feature MUST work on macOS, Windows and Linux, or the change MUST say which platform lacks it and why (in the change file and the README). Platform-specific code MUST sit behind `#[cfg(...)]` functions with the same signature on every platform, not scattered through callers. Every change MUST compile for all three targets (`cargo check --target <t>`, or CI once it exists).

Rationale: the README promises all three, and the developer usually tests on only one.

### III. Test the Logic
Pure logic (config parsing and defaults, pattern matching, process-tree grouping, threshold levels, memory formatting) MUST have unit tests, and a change to it MUST come with a failing test first. Code that only calls the OS, the tray or notifications MAY go untested, and MUST then be kept thin, with its decisions moved into testable functions. `cargo clippy --all-targets -- -D warnings` MUST NOT gain new warnings beyond `.sdlc/baseline.md`.

Rationale: the OS and GUI parts are hard to test automatically, so the decisions have to live where tests can reach them.

### IV. Small and Cheap
The core binary (`bloatwatch`, which also runs the Linux tray and `--serve`) SHOULD stay under 2 MB. A native UI shell (the macOS SwiftUI app, the Windows WinUI 3 app) SHOULD stay under 10 MB, framework-dependent on Windows. Nothing MAY embed a webview or a browser engine. One sampling pass MUST NOT block the event loop or the UI noticeably, and bloatwatch's own memory, core and shell together, SHOULD stay well under 50 MB. A change that grows either binary by more than 20% MUST state why.

Rationale: a watchdog for bloated apps that is itself bloated defeats its purpose. Native shells cost some size, so they get their own budget.

### V. Simplicity
Changes MUST be the smallest that meet the acceptance criteria. New abstractions, options, configuration, public exports and dependencies MUST be justified by a current requirement, not a possible future one; an abstraction with a single implementation needs a written reason. Comments MUST explain *why*, never restate the code or its change history; doc comments are for exported API and are one line unless the contract needs more.

### VI. Lean Dependencies
Dependencies MUST be pinned by `Cargo.lock` (committed), and a new crate MUST be added with a stated reason and a check of its size and maintenance. A config key MUST keep working across versions or the change MUST migrate it with a clear message; an unknown or broken config MUST NOT crash the app silently.

Rationale: users' config files outlive releases, and every crate adds size and supply-chain risk.

## Development Workflow

- Verify before ship: `cargo test`, `cargo clippy --all-targets -- -D warnings` (against the baseline) and `cargo build --release` MUST pass.
- Changes that touch `src/control.rs` (quitting, killing, launching processes) get a manual check on at least the developer's platform with a real app, recorded in the change file.

## Governance

This constitution overrides other practices in this repo. Amendments are made through `/sdlc:project-constitution`, with a version bump (MAJOR: a principle removed or redefined; MINOR: one added or expanded; PATCH: wording). Reviews check changes against it; a MUST violation blocks the change.

**Version**: 1.1.0 | **Ratified**: 2026-12-03 | **Last Amended**: 2026-12-03
