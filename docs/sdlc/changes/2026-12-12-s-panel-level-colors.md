# Panel level colors

## Why

**Request (verbatim):** Đổi màu menu

Clarified with the user: change the colors in the macOS panel only (the RAM bar and the level label): ok = mint, warn = yellow, alert = pink, as system colors so they follow dark mode; the menu bar dot keeps green / orange / red.

## Decisions

| Decision | Ruled out | Why |
|---|---|---|
| New `Level.panelColor` used by the panel's RAM bar and level label | changing `Level.color` | `Level.color` also colors the menu bar dot, which the user wants unchanged |
| SwiftUI system colors `.mint`, `.yellow`, `.pink` | hex values | system colors adapt to light and dark mode |

**Proposals not asked for:** None

## Acceptance criteria

- **AC-001** Given each level, the panel color is ok → mint, warn → yellow, alert → pink, while the menu bar color stays ok → green, warn → orange, alert → red.

## Acceptance tests

| AC | Test | Run |
|---|---|---|
| AC-001 | macos/Tests/BloatwatchTests/PanelModelTests.swift › PanelModelTests.testPanelLevelColors | `swift test --package-path macos --filter PanelModelTests.testPanelLevelColors` |

## Definition of Done

- [x] README updated where user-visible behaviour, config keys or CLI flags changed — n/a: README doesn't describe the panel colors
- [x] config.example.toml and default_config updated when a config key is added or changed — n/a: no config key changed
- [x] Release build run by hand on the developer's OS, tray or --print output checked — `swift build --package-path macos -c release` passed on macOS; the panel's look was not checked by eye in this session
- [x] README roadmap checkbox ticked when a roadmap item ships — n/a: not a roadmap item

## Must never break

- The menu bar dot colors (green / orange / red) and the rest of the panel.

## Out of scope

- Windows and Linux menus.

## Review

No review ran: no trigger fired.
