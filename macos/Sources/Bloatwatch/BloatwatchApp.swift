import AppKit
import SwiftUI

@main
struct BloatwatchApp: App {
    @StateObject private var panel: PanelModel
    @StateObject private var settings: SettingsModel
    private let notifier: Notifier

    init() {
        // Menu bar only, also under `swift run` where there is no Info.plist saying LSUIElement
        NSApplication.shared.setActivationPolicy(.accessory)
        // A write to a core that just died must fail with EPIPE, not kill the app
        signal(SIGPIPE, SIG_IGN)
        let connection = CoreConnection(transport: ProcessTransport())
        let notifier = Notifier()
        let panel = PanelModel(connection: connection, notifier: notifier)
        notifier.onRestart = { [weak panel] app in
            MainActor.assumeIsolated { panel?.restartFromNotification(app: app) }
        }
        panel.start()
        self.notifier = notifier
        _panel = StateObject(wrappedValue: panel)
        _settings = StateObject(wrappedValue: SettingsModel(connection: connection))
    }

    var body: some Scene {
        MenuBarExtra {
            PanelView(panel: panel)
        } label: {
            MenuBarLabel(panel: panel)
        }
        .menuBarExtraStyle(.window)

        Settings {
            SettingsView(settings: settings)
        }
    }
}

struct MenuBarLabel: View {
    @ObservedObject var panel: PanelModel

    var body: some View {
        if case .stopped = panel.state {
            Image(systemName: "exclamationmark.triangle")
        } else {
            HStack(spacing: 4) {
                Image(nsImage: Self.dot(panel.heaviest == nil ? .secondaryLabelColor : NSColor(panel.menuBarLevel.color)))
                Text(panel.menuBarTitle).monospacedDigit()
            }
        }
    }

    /// Menu bar images render as templates (one colour); a non-template image keeps the level colour.
    static func dot(_ color: NSColor) -> NSImage {
        let image = NSImage(size: NSSize(width: 8, height: 8), flipped: false) { rect in
            color.setFill()
            NSBezierPath(ovalIn: rect).fill()
            return true
        }
        image.isTemplate = false
        return image
    }
}
