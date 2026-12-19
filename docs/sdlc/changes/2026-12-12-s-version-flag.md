# --version flag

## Why

**Request (verbatim):** Thêm cờ dòng lệnh --version in ra tên và phiên bản của bloatwatch (lấy từ Cargo.toml), kèm test

Users and scripts need to know which bloatwatch build they run (bug reports, checking an upgrade). `bloatwatch --version` prints `bloatwatch <version>`, both taken from Cargo.toml at compile time, and exits.

**The user's words:** None asked.

## Decisions

| Decision | Ruled out | Why |
|---|---|---|
| `env!("CARGO_PKG_NAME")` and `env!("CARGO_PKG_VERSION")` | hard-coded string, a build script, clap | Cargo sets them from Cargo.toml; no new dependency (constitution VI) |
| Checked before the config is loaded | after `config::load()` like `--print` | asking for the version must not create or read the user's config file |
| Only `--version` | also `-V` | the request names `--version` only (constitution V) |

**Proposals not asked for:** None

## Acceptance criteria

- **AC-001** Given the built binary, when run with `--version`, then it prints exactly `bloatwatch <version from Cargo.toml>` on one line to stdout and exits 0.
- **AC-002** Given `BLOATWATCH_CONFIG` points to a file that doesn't exist, when run with `--version`, then the file is still not created.

## Acceptance tests

| AC | Test | Run |
|---|---|---|
| AC-001 | tests/version_cli.rs › version_prints_name_and_cargo_version | `cargo test --test version_cli version_prints_name_and_cargo_version` |
| AC-002 | tests/version_cli.rs › version_does_not_create_config | `cargo test --test version_cli version_does_not_create_config` |

## Definition of Done

- [x] README updated where user-visible behaviour, config keys or CLI flags changed — `--version` line added to the CLI block in README.md
- [x] config.example.toml and default_config updated when a config key is added or changed — n/a: no config key changed
- [x] Release build run by hand on the developer's OS, tray or --print output checked — macOS: `target/release/bloatwatch --version` printed `bloatwatch 0.1.0`; `--print` unchanged
- [x] README roadmap checkbox ticked when a roadmap item ships — n/a: not a roadmap item

## Must never break

- `--print`, `--serve`, `--restart`, `--quit` and the tray behave as before.

## Out of scope

- `-V` short flag, and a full `--help`.
- On Windows the release binary uses the `windows` subsystem, so `--version` (like `--print`) prints nothing in a console there; unchanged by this change.

## Review

No review ran: no trigger fired.
