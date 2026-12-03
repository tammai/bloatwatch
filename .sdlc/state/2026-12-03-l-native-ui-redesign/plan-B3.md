# Part plan: Native UI redesign B3 — Windows WinUI 3 app

**Record:** the feature's change file (`scaffold.py paths <feature>` → `change`) · **Backlog:** [backlog.md](backlog.md)

No Windows here. The user chose to install the .NET 8 SDK (`~/.dotnet`) and test the view models on this Mac, and
not to push: the WinUI project is written but first compiled by `windows.yml` on a push. So everything testable
lives in a portable `net8.0` library, `Bloatwatch.Core`, mirroring the macOS models; the WinUI project is views,
tray, toasts and the login item only.

## Tasks

1. **Portable core client and view models** — AC-009, AC-008
   - Files: `windows/Bloatwatch.Core/Bloatwatch.Core.csproj`, `windows/Bloatwatch.Core/Protocol.cs`, `windows/Bloatwatch.Core/CoreConnection.cs`, `windows/Bloatwatch.Core/PanelViewModel.cs`, `windows/Bloatwatch.Core/SettingsViewModel.cs`, `windows/Bloatwatch.Core/Strings.cs`, `windows/Bloatwatch.Tests/Bloatwatch.Tests.csproj`, `windows/Bloatwatch.Tests/PanelViewModelTests.cs`, `windows/Bloatwatch.Tests/SettingsViewModelTests.cs`, `windows/Bloatwatch.Tests/LocalizationTests.cs`
   - Test first: snapshot → tray text, heaviest, rows by RAM, stopped on core exit; restart only after confirm, reply in the row; one alert per crossing and the toast's Restart needs no confirm; Settings shows the core's save error; exe path → name and `\name.exe` pattern; en-US and vi-VN .resw hold the same keys and placeholders; OS language with English fallback
   - Then: System.Text.Json mirror of the `--serve` lines, replies matched by id, the same model shape as macOS.
2. **WinUI 3 app** — AC-009, AC-008, AC-011, AC-012
   - Files: `windows/Bloatwatch/Bloatwatch.csproj`, `windows/Bloatwatch/App.xaml`, `windows/Bloatwatch/App.xaml.cs`, `windows/Bloatwatch/FlyoutWindow.xaml`, `windows/Bloatwatch/FlyoutWindow.xaml.cs`, `windows/Bloatwatch/SettingsWindow.xaml`, `windows/Bloatwatch/SettingsWindow.xaml.cs`, `windows/Bloatwatch/Toasts.cs`, `windows/Bloatwatch/LoginItem.cs`, `windows/Bloatwatch/Strings/en-US/Resources.resw`, `windows/Bloatwatch/Strings/vi-VN/Resources.resw`
   - Then: H.NotifyIcon tray icon in the level colour opening a flyout (rows with RAM bar, CPU, processes, inline confirm), a Settings window with NavigationView (General, Apps), App SDK toasts with a Restart button, launch at login through the HKCU Run key.
3. **CI build** — AC-009
   - Files: `.github/workflows/windows.yml`
   - Then: windows-latest: release core, `dotnet test` the view models, `dotnet build` the WinUI app (x64).

## Public Surface

- env `BLOATWATCH_CORE` — AC-009
