# Known failures baseline

<!-- Written by /sdlc:setup (sdlc v3.26.0). Yours from then on: the plugin never overwrites it.
     Review (Stage 3) fails only on failures NOT listed here. Rules:
     - Shrinks on its own: when a listed item passes, the build removes it and says so in the change file's `## Review`.
     - Never grows silently: adding an item needs the user's OK and a Deviations entry in that feature's state.md.
     - Fixing items is its own S-track work, not a side job inside a feature. -->

Recorded: 2026-12-03 at commit f343a5a, running each command in `.sdlc/config.json`

## Failing tests

| Package | Test (file › name) | Failure, one line | Since |
|---|---|---|---|
| — | none | | |

## Lint and type errors

Counts per rule and file. Review fails if any count goes **up**, or a rule/file appears that isn't listed.

| Package | Tool | Rule | File | Count |
|---|---|---|---|---|
| (root) | clippy | collapsible_if | src/monitor.rs | 1 |
| (root) | clippy | collapsible_if | src/main.rs | 1 |
| (root) | clippy | unnecessary_map_or | src/monitor.rs | 1 |

## Build warnings / other

- `cargo clippy --all-targets -- -D warnings` exits 101 today because of the 3 lints above (it's the `lint` command, so it fails as a whole until they're fixed).
- `cargo test` passes with 0 tests.
