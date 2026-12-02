# bloatwatch: product requirements

<!-- Written by /sdlc:setup from the code and docs (brownfield), approved by the user.
     Yours from then on: sdlc never overwrites it, and eject keeps it. About 1–2 pages; Define reads it as background
     (goals, non-goals, audience) when a change touches product scope. A line setup guessed ends "(inferred, confirm)":
     confirm or fix it, then drop the marker. -->

## Problem

Electron and WebView2 apps (Teams, Slack, Discord, new Outlook, Chrome…) grow their RAM and CPU use over a day, and the OS shows it split across dozens of helper processes, so it's hard to see which app is the real hog. Restarting such an app fixes it, but only the user knows when it's safe to do so (not mid-meeting).

## Users and audience

- Desktop users on macOS, Windows or Linux who keep several resource-hungry chat and browser apps open all day (inferred, confirm).
- Power users who script it: restart or quit an app from the CLI, a hotkey or Raycast.

## Goals and non-goals

**Goals**
- Show at a glance how much RAM each watched app really uses, counting all its child processes.
- Warn when an app crosses a threshold (yellow, then red plus one notification).
- Let the user restart or quit a bloated app in one click, when they choose.
- Stay tiny itself: about 1.5 MB binary, no webview.

**Non-goals**
- Killing or restarting an app behind the user's back. Any automatic restart must be opt-in (README: "Không tự kill app sau lưng bạn"; roadmap: auto-restart only as opt-in).

## Core capabilities

1. Group each configured app's matching processes with all their descendants, and sample RAM and CPU every `interval_secs`.
2. Tray icon coloured by the heaviest app (green, yellow over `warn_mb`, red over `alert_mb`), with RAM shown beside it on macOS/Linux and in the tooltip on Windows.
3. A per-app menu with Restart (graceful quit, wait 8 s, hard-kill leftovers, relaunch in the background) and Quit.
4. A TOML config with per-app match patterns, thresholds and launch commands, created on first run and reloadable from the menu. `BLOATWATCH_CONFIG` overrides its path.
5. A CLI: `--print` to check patterns, plus `--restart <name>` and `--quit <name>`.

## Constraints

- Cross-platform: macOS, Windows and Linux, the last needing libgtk-3, libxdo and libayatana-appindicator3.
- RAM is the sum of each process's RSS or working set, so shared memory is double-counted. That's good enough for trends, not exact.
- Restart doesn't know whether the user is in a meeting.
- Low overhead: sampling must not itself become a noticeable CPU or RAM cost (inferred, confirm).

## Success measures

- The numbers in `--print` match the app's footprint in Activity Monitor or Task Manager closely enough to rank apps the same way (inferred, confirm).
- Restart brings the app back on every supported platform without leftover processes (inferred, confirm).
- bloatwatch's own RSS stays small, well under 50 MB (inferred, confirm).

## Open questions

- Roadmap order: meeting indicator (mic in use), RAM sparkline, auto-detecting Electron/WebView2 apps, opt-in auto-restart, `.app` packaging and an installer with an autostart toggle. Which comes first?
