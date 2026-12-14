# Add the --info flag

## Why

**Request (verbatim):** Trước khi làm, hỏi tôi nên đặt tên cờ là --about hay --info, rồi thêm cờ đó.

A quick way to see which bloatwatch build is installed and which config file it reads. The config path differs per OS and `BLOATWATCH_CONFIG` can override it, so a user often has to guess. Today the only way to see it is `--print`, which also samples every app and takes a second.

**The user's words:** asked "--about or --info?", answered `--info`.

## Decisions

| Decision | Ruled out | Why |
|---|---|---|
| Name the flag `--info` | `--about` | the user's choice |
| `bloatwatch --info` prints two lines, `bloatwatch <version>` then `config: <path>`, and exits 0 without sampling or starting the tray | also printing app count, OS or sampling stats | the request names no content; version and config path are what `--print` can't give cheaply. Smallest useful output (constitution V) |
| Same output on every OS; plain stdout, no language switch | localising it | the lines are a name, a version and a path, no prose to translate |

**Proposals not asked for:** None

## Acceptance criteria

- **AC-001** Given any config, when the user runs `bloatwatch --info`, then it prints `bloatwatch <crate version>` and exits 0 within a few seconds, without starting the tray.
- **AC-002** Given `BLOATWATCH_CONFIG` points at a file, when the user runs `bloatwatch --info`, then it prints `config: <that path>`.

## Acceptance tests

| AC | Test | Run |
|---|---|---|
| AC-001 | tests/info_cli.rs › info_prints_version_and_exits | `cargo test --test info_cli info_prints_version_and_exits -- --exact` |
| AC-002 | tests/info_cli.rs › info_prints_config_path_from_env | `cargo test --test info_cli info_prints_config_path_from_env -- --exact` |

## Definition of Done

- [x] README updated where user-visible behaviour, config keys or CLI flags changed — `--info` line added under "Dùng"
- [x] config.example.toml and default_config updated when a config key is added or changed — n/a: no config key changed
- [x] Release build run by hand on the developer's OS, tray or --print output checked — macOS: `target/release/bloatwatch --info` printed `bloatwatch 0.1.0` and the config path, exit 0
- [x] README roadmap checkbox ticked when a roadmap item ships — n/a: not a roadmap item

## Must never break

- `--print`, `--serve`, `--restart` and `--quit` behave as before; running with no flag still starts the tray.

## Out of scope

- A `--version` alias, a `--help` screen, or showing apps or sampling data in `--info`.

## Review

No review ran: no trigger fired.
