import Foundation
import Testing
@testable import Bloatwatch

@MainActor
struct SettingsModelTests {
    let configReply = #"""
    {"type":"result","id":ID,"ok":true,"config":{"interval_secs":10,"warn_mb":1500,"alert_mb":2500,
     "apps":[{"name":"Slack","match":["Slack.app/","\\slack.exe"]},
             {"name":"Chrome","match":["Google Chrome.app/"],"warn_mb":3000,"alert_mb":6000,"launch_windows":"x"}]}}
    """#

    func loaded() throws -> (SettingsModel, FakeTransport) {
        let transport = FakeTransport()
        let connection = CoreConnection(transport: transport)
        try connection.start()
        let settings = SettingsModel(connection: connection)
        settings.load()
        let id = try #require(transport.sent.last?["id"] as? Int)
        #expect(transport.sent.last?["cmd"] as? String == "get_config")
        transport.receive(configReply.replacingOccurrences(of: "ID", with: String(id)).replacingOccurrences(of: "\n", with: ""))
        return (settings, transport)
    }

    @Test func testSaveShowsCoreError() throws {
        let (settings, transport) = try loaded()
        let draft = try #require(settings.draft)
        #expect(draft.apps.map(\.name) == ["Slack", "Chrome"])
        #expect(!settings.isDirty)

        settings.draft?.warnMB = 3000
        settings.draft?.alertMB = 2000
        #expect(settings.isDirty)
        settings.save()
        let sent = try #require(transport.sent.last)
        #expect(sent["cmd"] as? String == "save_config")
        let config = try #require(sent["config"] as? [String: Any])
        #expect(config["warn_mb"] as? Int == 3000)
        #expect(config["alert_mb"] as? Int == 2000)
        let apps = try #require(config["apps"] as? [[String: Any]])
        #expect(apps[0]["match"] as? [String] == ["Slack.app/", "\\slack.exe"])
        #expect(apps[0]["warn_mb"] == nil)
        // Fields the Mac UI doesn't edit are sent back untouched
        #expect(apps[1]["launch_windows"] as? String == "x")
        #expect(settings.isSaving)

        let id = try #require(sent["id"] as? Int)
        transport.receive(#"{"type":"result","id":\#(id),"ok":false,"error":"alert_mb (2000) must be above warn_mb (3000)"}"#)
        #expect(settings.error == "alert_mb (2000) must be above warn_mb (3000)")
        #expect(!settings.isSaving)
        #expect(settings.draft?.warnMB == 3000)  // the user's edit is kept to fix
        #expect(settings.isDirty)

        settings.draft?.alertMB = 4000
        settings.save()
        let okID = try #require(transport.sent.last?["id"] as? Int)
        transport.receive(#"{"type":"result","id":\#(okID),"ok":true}"#)
        #expect(settings.error == nil)
        #expect(!settings.isDirty)
        #expect(settings.savedAt != nil)
    }

    @Test func testAddFromRunningProcessSuggestsPattern() throws {
        let slack = AppSuggestion(exePath: "/Applications/Slack.app/Contents/MacOS/Slack")
        #expect(slack.name == "Slack")
        #expect(slack.pattern == "Slack.app/")

        let helper = AppSuggestion(exePath: "/Applications/Google Chrome.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper")
        #expect(helper.name == "Google Chrome")
        #expect(helper.pattern == "Google Chrome.app/")

        let tool = AppSuggestion(exePath: "/usr/local/bin/node")
        #expect(tool.name == "node")
        #expect(tool.pattern == "/usr/local/bin/node")

        let list = AppSuggestion.list(from: [
            "/Applications/Slack.app/Contents/MacOS/Slack",
            "/Applications/Slack.app/Contents/Frameworks/Slack Helper.app/Contents/MacOS/Slack Helper",
            "/usr/local/bin/node",
        ])
        #expect(list.map(\.name) == ["node", "Slack"])

        let (settings, _) = try loaded()
        settings.add(slack)
        #expect(settings.draft?.apps.last?.name == "Slack 2")
        #expect(settings.draft?.apps.last?.patterns == ["Slack.app/"])
        #expect(settings.selection == settings.draft?.apps.last?.id)
    }
}
