# Unit tests for the sampling logic

## Why

Request: "fix clippy lints and add unit tests" (the lint half shipped on its own as commit 1a15dd9).

bloatwatch has 0 tests. Constitution III requires unit tests for pure logic (pattern matching, process-tree grouping, threshold levels, formatting, config parsing), but that logic sits inside `Sampler::stats_for`, which takes live `sysinfo` processes, so no test can reach it.

## Decisions

- Pull three pure functions out of `Sampler::stats_for` in `src/monitor.rs` (`matching_pids`, `collect_group`, `level_for`) and test those. `stats_for` calls them, so behaviour is unchanged. Ruled out: mocking `sysinfo` (no trait to mock, and it would mean a new dependency) and integration tests against real processes (flaky, and they depend on the OS).
- The functions stay private to the module. Tests live in `#[cfg(test)] mod tests` in the same file (the Rust convention), so the crate's public surface doesn't change.
- Picking the main process (bundle heuristics plus subtree size) stays inline for now. Extracting it needs a parent lookup passed in, which is more than this change needs.
- `fmt_mem` and config parsing (`src/config.rs`) already are pure functions. They get regression tests that pass from the start. They're listed under Must never break, not as ACs, because a test that passes before the code exists proves nothing new.

## Acceptance criteria

- AC-001: `matching_pids` returns the pids whose lowercased exe path contains any pattern, case-insensitively, and no others.
- AC-002: `collect_group` returns the matched pids plus all their descendants at any depth, ignores unrelated processes, and terminates on a cycle in the parent map.
- AC-003: `level_for` returns Ok below warn, Warn at or above warn, and Alert at or above alert (thresholds in MB, memory in bytes).

## Acceptance tests

| AC | Test | Run |
|---|---|---|
| AC-001 | src/monitor.rs › monitor::tests::matching_is_case_insensitive_substring | `cargo test monitor::tests::matching_is_case_insensitive_substring -- --exact` |
| AC-002 | src/monitor.rs › monitor::tests::group_includes_all_descendants | `cargo test monitor::tests::group_includes_all_descendants -- --exact` |
| AC-003 | src/monitor.rs › monitor::tests::level_thresholds_are_inclusive | `cargo test monitor::tests::level_thresholds_are_inclusive -- --exact` |

## Must never break

- `--print` output and the tray numbers for the same processes: same pids grouped, same memory, same level.
- `fmt_mem` (MB below 1 GB, one-decimal GB above): `monitor::tests::fmt_mem_units`.
- The bundled `config.example.toml` parses, and missing keys take the defaults (10 s, 1500 MB, 2500 MB): `config::tests::example_config_parses`, `config::tests::defaults_apply_when_missing`.
- `cargo clippy --all-targets -- -D warnings` stays clean.

## Out of scope

- Tests for `control.rs` (quit, kill, launch) and the tray or menu glue in `main.rs`: OS and GUI calls, which Constitution III allows to go untested while they stay thin.
- Extracting the main-process selection.
- Running rustfmt over the whole repo (it isn't rustfmt-clean today; that's its own change).
- CI.

## Definition of Done

- [x] README updated where user-visible behaviour, config keys or CLI flags changed — n/a: no user-visible change
- [x] config.example.toml and default_config updated when a config key is added or changed — n/a: no config key changed
- [x] Release build run by hand on the developer's OS, tray or --print output checked — macOS: `--print` shows Teams 25 MB / 1 process and Chrome 2.2 GB / 15 processes, the same as before the refactor
- [x] README roadmap checkbox ticked when a roadmap item ships — n/a: not a roadmap item

## Review

No review ran: no trigger fired.
