import Foundation
import Testing
@testable import Bloatwatch

@MainActor
struct ReviewFixTests {
    @Test func testSecondActionWhileWorkingIsNotSent() throws {
        let transport = FakeTransport()
        let panel = PanelModel(connection: CoreConnection(transport: transport), notifier: nil)
        panel.start()
        transport.receive(snapshotLine([("Teams", true, 2600, "alert")], heaviest: 0))

        panel.request(.restart, app: "Teams")
        panel.confirmPending()
        #expect(transport.sent.count == 1)
        // The notification's Restart for the same app while the first one runs
        panel.restartFromNotification(app: "Teams")
        panel.request(.quit, app: "Teams")
        panel.confirmPending()
        #expect(transport.sent.count == 1)
        #expect(panel.status(for: "Teams") == .working(.restart))
    }

    @Test func testSettingsKnowsTheConfigFileIsBroken() throws {
        let transport = FakeTransport()
        let connection = CoreConnection(transport: transport)
        try connection.start()
        let settings = SettingsModel(connection: connection)
        settings.load()
        let id = try #require(transport.sent.last?["id"] as? Int)
        transport.receive(#"{"type":"result","id":\#(id),"ok":true,"config_error":"line 3: expected ]","config":{"interval_secs":10,"warn_mb":1500,"alert_mb":2500,"apps":[]}}"#)
        #expect(settings.configError == "line 3: expected ]")

        settings.save()
        let saveID = try #require(transport.sent.last?["id"] as? Int)
        transport.receive(#"{"type":"result","id":\#(saveID),"ok":true,"backup":"/x/config.toml.bak"}"#)
        #expect(settings.configError == nil)
        #expect(settings.backup == "/x/config.toml.bak")
    }

    @Test func testCoreRunsInTheUILanguage() {
        #expect(ProcessTransport.arguments(language: "vi") == ["--serve", "--lang", "vi"])
        #expect(ProcessTransport.arguments(language: "en") == ["--serve", "--lang", "en"])
    }
}
