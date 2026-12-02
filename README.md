# bloatwatch

Tray app viết bằng Rust, theo dõi RAM/CPU của những app ngốn tài nguyên (Teams, Slack, Discord, Outlook mới, Chrome… tức các app Electron/WebView2) và cho bạn **tự bấm Restart khi tiện**. Không tự kill app sau lưng bạn.

- Một app = process khớp pattern **+ toàn bộ process con** (WebView2, Electron helper, renderer, GPU…). Nhờ vậy con số hiển thị gần với lượng RAM app thật sự chiếm.
- Icon tray đổi màu theo app nặng nhất: 🟢 bình thường · 🟡 vượt `warn_mb` · 🔴 vượt `alert_mb`, có notification một lần mỗi khi vượt ngưỡng đỏ.
- macOS/Linux hiện số RAM cạnh icon. Windows xem trong tooltip.
- Menu của từng app có **Restart** (thoát êm → chờ 8 giây → kill cứng phần còn sót → mở lại ở chế độ nền) và **Quit**.
- Bản thân bloatwatch: binary ~1.5 MB, không có webview.

## Build

Cần Rust (https://rustup.rs).

```bash
cargo build --release
# macOS/Linux: target/release/bloatwatch
# Windows:     target\release\bloatwatch.exe
```

Linux cần thêm: `libgtk-3-dev libxdo-dev libayatana-appindicator3-dev`.

## Dùng

```bash
bloatwatch                      # chạy tray app
bloatwatch --print              # in số liệu ra terminal: kiểm tra pattern có khớp không
bloatwatch --restart "Microsoft Teams"   # restart từ CLI (gán phím tắt, Raycast, script…)
bloatwatch --quit Slack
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
