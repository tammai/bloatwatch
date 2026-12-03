using Bloatwatch.Core;
using System.Text.Json.Nodes;
using Xunit;

namespace Bloatwatch.Tests;

public class SettingsViewModelTests
{
    const string ConfigReply = """
        {"type":"result","id":ID,"ok":true,"config":{"interval_secs":10,"warn_mb":1500,"alert_mb":2500,
         "apps":[{"name":"Slack","match":["Slack.app/","\\slack.exe"]},
                 {"name":"Chrome","match":["\\chrome.exe"],"warn_mb":3000,"alert_mb":6000,"launch_macos":"x"}]}}
        """;

    static (SettingsViewModel, FakeTransport) Loaded()
    {
        var transport = new FakeTransport();
        var connection = new CoreConnection(transport);
        connection.Start();
        var settings = new SettingsViewModel(connection);
        settings.Load();
        var request = transport.Sent[^1];
        Assert.Equal("get_config", (string?)request["cmd"]);
        transport.Receive(ConfigReply.Replace("ID", ((int)request["id"]!).ToString()).ReplaceLineEndings(""));
        return (settings, transport);
    }

    [Fact]
    public void SaveShowsCoreError()
    {
        var (settings, transport) = Loaded();
        Assert.Equal(new[] { "Slack", "Chrome" }, settings.Draft!.Apps.Select(a => a.Name));
        Assert.False(settings.IsDirty);

        settings.Draft.WarnMb = 3000;
        settings.Draft.AlertMb = 2000;
        Assert.True(settings.IsDirty);
        settings.Save();
        var sent = transport.Sent[^1];
        Assert.Equal("save_config", (string?)sent["cmd"]);
        var config = sent["config"]!.AsObject();
        Assert.Equal(3000, (int)config["warn_mb"]!);
        Assert.Equal(2000, (int)config["alert_mb"]!);
        var apps = config["apps"]!.AsArray();
        Assert.Equal(new[] { "Slack.app/", "\\slack.exe" }, apps[0]!["match"]!.AsArray().Select(p => (string?)p));
        Assert.False(apps[0]!.AsObject().ContainsKey("warn_mb"));
        // Fields the Windows UI doesn't edit are sent back untouched
        Assert.Equal("x", (string?)apps[1]!["launch_macos"]);
        Assert.True(settings.IsSaving);

        transport.Receive($$"""{"type":"result","id":{{(int)sent["id"]!}},"ok":false,"error":"alert_mb (2000) must be above warn_mb (3000)"}""");
        Assert.Equal("alert_mb (2000) must be above warn_mb (3000)", settings.Error);
        Assert.False(settings.IsSaving);
        Assert.Equal(3000UL, settings.Draft.WarnMb);
        Assert.True(settings.IsDirty);

        settings.Draft.AlertMb = 4000;
        settings.Save();
        transport.Receive($$"""{"type":"result","id":{{(int)transport.Sent[^1]["id"]!}},"ok":true}""");
        Assert.Null(settings.Error);
        Assert.False(settings.IsDirty);
        Assert.NotNull(settings.SavedAt);
    }

    [Fact]
    public void BlankPatternLinesAreNotSaved()
    {
        var (settings, transport) = Loaded();
        settings.Draft!.Apps[0].PatternsText = "Slack.app/\n\n  \n\\slack.exe\n";
        settings.Save();
        var apps = transport.Sent[^1]["config"]!["apps"]!.AsArray();
        Assert.Equal(new[] { "Slack.app/", "\\slack.exe" }, apps[0]!["match"]!.AsArray().Select(p => (string?)p));
    }

    [Fact]
    public void AddFromRunningProcessSuggestsPattern()
    {
        var slack = new AppSuggestion(@"C:\Users\me\AppData\Local\slack\app-4.41.105\slack.exe");
        Assert.Equal("slack", slack.Name);
        Assert.Equal(@"\slack.exe", slack.Pattern);

        var list = AppSuggestion.List(new[]
        {
            @"C:\Program Files\Google\Chrome\Application\chrome.exe",
            @"C:\Program Files\Google\Chrome\Application\CHROME.EXE",
            @"C:\Windows\System32\notepad.exe",
        });
        Assert.Equal(new[] { "chrome", "notepad" }, list.Select(s => s.Name));

        var (settings, _) = Loaded();
        settings.Add(new AppSuggestion(@"C:\x\Slack.exe"));
        Assert.Equal("Slack 2", settings.Draft!.Apps[^1].Name);
        Assert.Equal(new[] { @"\Slack.exe" }, settings.Draft.Apps[^1].Patterns);
        Assert.Same(settings.Draft.Apps[^1], settings.Selected);
    }
}
