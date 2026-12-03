---
type: gotcha
title: Building the unpackaged WinUI 3 app with dotnet build
description: EnableMsixTooling is needed even unpackaged; the app only builds on Windows.
---

# Building the unpackaged WinUI 3 app with dotnet build

- `windows/Bloatwatch` (WinUI 3, `WindowsPackageType=None`) fails `dotnet build` with **MSB4062** on the PRI `ExpandPriContent` task unless the project sets `<EnableMsixTooling>true</EnableMsixTooling>`. The App SDK's resource tasks ship with the MSIX tooling.
- The WinUI project builds only on Windows. On macOS or Linux, run `dotnet test windows/Bloatwatch.Tests`: it covers the portable `Bloatwatch.Core` view models. `.github/workflows/windows.yml` compiles the app itself on windows-latest. Push and read that run before calling a XAML change done.
- Strings are `.resw` files read directly by `Strings.cs`, so the unpackaged app needs no `resources.pri` lookup.
