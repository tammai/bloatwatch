# bloatwatch

Tray app viết bằng Rust, theo dõi RAM/CPU của những app ngốn tài nguyên (Teams, Slack, Discord, Outlook mới, Chrome… tức các app Electron/WebView2) và cho bạn **tự bấm Restart khi tiện**. Không tự kill app sau lưng bạn.

- Một app = process khớp pattern **+ toàn bộ process con** (WebView2, Electron helper, renderer, GPU…). Nhờ vậy con số hiển thị gần với lượng RAM app thật sự chiếm.
- Icon tray đổi màu theo app nặng nhất: 🟢 bình thường · 🟡 vượt `warn_mb` · 🔴 vượt `alert_mb`, có notification một lần mỗi khi vượt ngưỡng đỏ.
- macOS/Linux hiện số RAM cạnh icon. Windows xem trong tooltip.
- Menu của từng app có **Restart** (thoát êm → chờ 8 giây → kill cứng phần còn sót → mở lại ở chế độ nền) và **Quit**.
- Bản thân bloatwatch: binary ~1.5 MB, không có webview.
- Giao diện theo từng hệ điều hành (xem [Giao diện](#giao-diện)): app SwiftUI trên macOS, WinUI 3 trên Windows, menu tray trên Linux. Chữ hiện bằng tiếng Anh hoặc tiếng Việt theo ngôn ngữ của máy.

## Build

Cần Rust (https://rustup.rs).

```bash
cargo build --release
# macOS/Linux: target/release/bloatwatch
# Windows:     target\release\bloatwatch.exe
```

Linux cần thêm: `libgtk-3-dev libxdo-dev libayatana-appindicator3-dev`.

## Giao diện

Cả ba đều dùng chung lõi Rust: app native chạy `bloatwatch --serve` làm tiến trình con và nói chuyện với nó qua JSON (mỗi dòng một object). Lõi tự thoát khi app đóng.

**macOS** (`macos/`, SwiftUI, cần macOS 14+): số RAM của app nặng nhất trên menu bar kèm chấm màu. Bấm vào để mở panel: mỗi app có thanh RAM, CPU, số process, nút Restart/Quit (hỏi lại trước khi làm). **Settings** chỉnh chu kỳ, ngưỡng, danh sách app (thêm từ app đang chạy) và bật mở cùng máy. Notification khi vượt ngưỡng đỏ có nút Restart.

```bash
macos/scripts/bundle.sh          # build lõi + app → macos/build/Bloatwatch.app (ký ad-hoc, chưa notarize)
```

**Windows** (`windows/`, WinUI 3, framework-dependent, cần Windows App SDK runtime): icon tray đổi màu, bấm vào mở flyout giống panel macOS. Có Settings, toast kèm nút Restart, mở cùng máy (khoá `Run` của user). Chỉ build được trên Windows:

```bash
cargo build --release
dotnet build windows/Bloatwatch/Bloatwatch.csproj -c Release -p:Platform=x64
```

**Linux**: chính tray app Rust ở trên. Mỗi dòng app hiện mức, RAM, CPU; submenu có Restart/Quit. **Settings…** mở file config để sửa tay (Linux không có cửa sổ cài đặt).

Lưu ý: lần đầu bấm **Save** trong Settings, file `config.toml` được ghi lại từ đầu nên các dòng comment bạn tự thêm và các khoá bloatwatch không biết sẽ mất. Nếu `config.toml` đang lỗi cú pháp, Settings báo trước và khi lưu sẽ giữ file cũ thành `config.toml.bak`. App nào trùng tên trong config được đổi thành `Tên (2)` khi mở bằng app native.

## Dùng

```bash
bloatwatch                      # chạy tray app
bloatwatch --version            # in tên và phiên bản (từ Cargo.toml)
bloatwatch --info               # in phiên bản và đường dẫn file config đang dùng
bloatwatch --print              # in số liệu ra terminal: kiểm tra pattern có khớp không
bloatwatch --restart "Microsoft Teams"   # restart từ CLI (gán phím tắt, Raycast, script…)
bloatwatch --quit Slack
bloatwatch --serve --lang vi    # cho app native: snapshot JSON mỗi chu kỳ trên stdout, nhận lệnh qua stdin; lỗi trả về bằng en hoặc vi
```

Lần chạy đầu, app tạo file config:

- macOS: `~/Library/Application Support/bloatwatch/config.toml`
- Windows: `%APPDATA%\bloatwatch\config.toml`
- Linux: `~/.config/bloatwatch/config.toml`

Muốn dùng file khác thì đặt biến môi trường `BLOATWATCH_CONFIG`. Sửa xong chọn **Reload config** trên menu.

### Thêm app

```toml
[[apps]]
name = "Figma"
match = ["Figma.app/", '\Figma.exe']   # chuỗi con trong đường dẫn file thực thi
alert_mb = 3000                        # tuỳ chọn: ngưỡng riêng
launch_windows = '...'                 # tuỳ chọn: lệnh mở lại nếu đoán sai
```

Nếu không biết đường dẫn: macOS xem Activity Monitor → app → Open Files and Ports. Windows xem Task Manager → Details → cột "Image path name". Sau đó chạy `--print` để kiểm tra.

## Chạy cùng hệ thống

**macOS**: copy binary vào `/usr/local/bin/`, rồi tạo `~/Library/LaunchAgents/dev.bloatwatch.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>dev.bloatwatch</string>
  <key>ProgramArguments</key><array><string>/usr/local/bin/bloatwatch</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
```

Sau đó chạy `launchctl load ~/Library/LaunchAgents/dev.bloatwatch.plist`.

**Windows**: `Win+R` → `shell:startup` → tạo shortcut tới `bloatwatch.exe`.

## Lưu ý

- RAM được cộng từ RSS/working set của từng process, nên có tính trùng phần bộ nhớ dùng chung. Số này hơi cao hơn thực tế, nhưng đủ chính xác để so sánh và theo dõi xu hướng.
- Restart **không** kiểm tra bạn có đang họp hay không. Bấm thì nó làm.
- Teams trên Windows khi nhận lệnh đóng thường thu xuống tray chứ không thoát, nên lúc nào cũng rơi vào bước kill cứng sau 8 giây. Đây là hành vi bình thường.

## Roadmap

- [ ] Hiện "đang họp" (mic đang dùng) ngay trên menu
- [ ] Biểu đồ RAM theo thời gian (sparkline trong tooltip)
- [ ] Tự phát hiện app Electron/WebView2, không cần khai báo pattern
- [ ] Tự restart theo điều kiện (opt-in)
- [ ] Đóng gói `.app` / installer, tuỳ chọn autostart ngay trong menu
