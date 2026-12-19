import Foundation
import Testing
@testable import Bloatwatch

/// Records what the app sends and lets a test play the core's side of the pipe.
final class FakeTransport: CoreTransport {
    var onLine: ((String) -> Void)?
    var onExit: ((String?) -> Void)?
    var sent: [[String: Any]] = []
    var started = 0

    func start() throws { started += 1 }
    func stop() {}
    func send(_ line: String) {
        let object = try? JSONSerialization.jsonObject(with: Data(line.utf8))
        sent.append(object as? [String: Any] ?? [:])
    }

    func receive(_ line: String) { onLine?(line) }
    func exit(_ reason: String?) { onExit?(reason) }
}

let MB: UInt64 = 1024 * 1024

func snapshotLine(_ apps: [(name: String, running: Bool, mb: UInt64, level: String)], heaviest: Int?) -> String {
    let items: [[String: Any]] = apps.map { a in
        [
            "name": a.name, "running": a.running, "mem_bytes": a.mb * MB, "cpu_pct": 12.5,
            "processes": a.running ? 4 : 0, "level": a.level, "warn_mb": 1500, "alert_mb": 2500,
        ]
    }
    var object: [String: Any] = ["type": "snapshot", "apps": items]
    object["heaviest"] = heaviest.map { $0 as Any } ?? NSNull()
    let data = try! JSONSerialization.data(withJSONObject: object)
    return String(decoding: data, as: UTF8.self)
}

@MainActor
struct PanelModelTests {
    func makePanel() -> (PanelModel, FakeTransport, RecordingNotifier) {
        let transport = FakeTransport()
        let notifier = RecordingNotifier()
        let connection = CoreConnection(transport: transport)
        let panel = PanelModel(connection: connection, notifier: notifier)
        panel.start()
        return (panel, transport, notifier)
    }

    @Test func testPanelLevelColors() {
        #expect([Level.ok, .warn, .alert].map(\.panelColor) == [.mint, .yellow, .pink])
        #expect([Level.ok, .warn, .alert].map(\.color) == [.green, .orange, .red])
    }

    @Test func testHeaviestAppAndSortedRows() throws {
        let (panel, transport, _) = makePanel()
        #expect(panel.state == .starting)

        transport.receive(snapshotLine([
            ("Slack", true, 800, "ok"),
            ("Teams", true, 2600, "alert"),
            ("Zoom", false, 0, "ok"),
            ("Chrome", true, 1700, "warn"),
        ], heaviest: 1))

        #expect(panel.state == .running)
        let heaviest = try #require(panel.heaviest)
        #expect(heaviest.name == "Teams")
        #expect(heaviest.level == .alert)
        #expect(panel.menuBarLevel == .alert)
        #expect(panel.menuBarTitle == "2.5 GB")
        #expect(panel.rows.map(\.name) == ["Teams", "Chrome", "Slack"])
        #expect(panel.notRunning.map(\.name) == ["Zoom"])
        let chrome = panel.rows[1]
        #expect(chrome.cpuPct == 12.5)
        #expect(chrome.processes == 4)
        #expect(chrome.level == .warn)
        #expect(abs(chrome.barFraction - 1700.0 / 2500.0) < 0.001)

        // Nothing running: no heaviest, and the title says so
        transport.receive(snapshotLine([("Slack", false, 0, "ok")], heaviest: nil))
        #expect(panel.heaviest == nil)
        #expect(panel.rows.isEmpty)
        #expect(panel.menuBarTitle == "—")

        // The core dies: a stopped state, never a frozen panel; Retry starts it again
        transport.exit("exit code 101")
        #expect(panel.state == .stopped("exit code 101"))
        #expect(panel.rows.isEmpty)
        panel.retry()
        #expect(transport.started == 2)
        #expect(panel.state == .starting)
    }

    @Test func testRestartNeedsConfirmation() throws {
        let (panel, transport, _) = makePanel()
        transport.receive(snapshotLine([("Slack", true, 800, "ok")], heaviest: 0))

        panel.request(.restart, app: "Slack")
        #expect(transport.sent.isEmpty)
        #expect(panel.pending == PendingAction(kind: .restart, app: "Slack"))

        panel.cancelPending()
        #expect(panel.pending == nil)
        #expect(transport.sent.isEmpty)

        panel.request(.restart, app: "Slack")
        panel.confirmPending()
        #expect(panel.pending == nil)
        let sent = try #require(transport.sent.first)
        #expect(sent["cmd"] as? String == "restart")
        #expect(sent["app"] as? String == "Slack")
        let id = try #require(sent["id"] as? Int)
        #expect(panel.status(for: "Slack") == .working(.restart))

        // A reply for some other request changes nothing
        transport.receive(#"{"type":"result","id":\#(id + 100),"ok":true}"#)
        #expect(panel.status(for: "Slack") == .working(.restart))

        transport.receive(#"{"type":"result","id":\#(id),"ok":true}"#)
        #expect(panel.status(for: "Slack") == .done(.restart))

        // A failure shows the core's error in the row
        panel.request(.quit, app: "Slack")
        panel.confirmPending()
        let quitID = try #require(transport.sent.last?["id"] as? Int)
        #expect(transport.sent.last?["cmd"] as? String == "quit")
        transport.receive(#"{"type":"result","id":\#(quitID),"ok":false,"error":"Slack is not running"}"#)
        #expect(panel.status(for: "Slack") == .failed("Slack is not running"))
    }

    @Test func testAlertCrossingNotifiesOnce() throws {
        let (panel, transport, notifier) = makePanel()
        transport.receive(snapshotLine([("Slack", true, 800, "ok"), ("Teams", true, 1600, "warn")], heaviest: 1))
        #expect(notifier.alerts.isEmpty)

        transport.receive(snapshotLine([("Slack", true, 800, "ok"), ("Teams", true, 2600, "alert")], heaviest: 1))
        #expect(notifier.alerts.map(\.name) == ["Teams"])

        // Still in Alert: no second notification
        transport.receive(snapshotLine([("Slack", true, 800, "ok"), ("Teams", true, 2700, "alert")], heaviest: 1))
        #expect(notifier.alerts.count == 1)

        // Back down, then up again: a new crossing
        transport.receive(snapshotLine([("Slack", true, 800, "ok"), ("Teams", true, 1000, "ok")], heaviest: 1))
        transport.receive(snapshotLine([("Slack", true, 800, "ok"), ("Teams", true, 2600, "alert")], heaviest: 1))
        #expect(notifier.alerts.count == 2)

        // The notification's Restart button is the request: sent with no confirmation
        panel.restartFromNotification(app: "Teams")
        #expect(panel.pending == nil)
        #expect(transport.sent.last?["cmd"] as? String == "restart")
        #expect(transport.sent.last?["app"] as? String == "Teams")
    }
}

final class RecordingNotifier: AlertNotifier {
    var alerts: [AppSnapshot] = []
    func postAlert(for app: AppSnapshot) { alerts.append(app) }
}
