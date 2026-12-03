---
type: gotcha
title: Building the macOS app with Command Line Tools only
description: XCTest, @State and the Swift Testing macros misbehave without Xcode selected.
---

# Building the macOS app with Command Line Tools only

`macos/` is a SwiftPM package built with `swift build` / `swift test`. When `xcode-select -p` points at `/Library/Developer/CommandLineTools`, which it can even with Xcode installed:

- **XCTest isn't there.** Write tests with Swift Testing (`import Testing`, `@Test`, `#expect`).
- **SwiftUI's `@State` macro plugin isn't found.** Views keep local state in a small `ObservableObject` (`LocalState` in `PanelView.swift`) held with `@StateObject`.
- **The Swift Testing macro plugin fails intermittently** ("plugin not found"). `macos/Package.swift` passes `-load-plugin-library` for CLT's `libTestingMacros.dylib`, but only when the developer dir (`DEVELOPER_DIR`, else `/var/db/xcode_select_link`) is CLT. `--build-system native` doesn't help.

With Xcode selected, none of this applies and the flag isn't added.
