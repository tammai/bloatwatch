using Bloatwatch.Core;
using Xunit;

namespace Bloatwatch.Tests;

public class ReviewFixTests
{
    [Fact]
    public void SecondActionWhileWorkingIsNotSent()
    {
        var transport = new FakeTransport();
        var panel = new PanelViewModel(new CoreConnection(transport), null);
        panel.Start();
        transport.Receive(Lines.Snapshot(0, ("Teams", true, 2600, "alert")));

        panel.Request(ActionKind.Restart, "Teams");
        panel.ConfirmPending();
        // The toast's Restart for the same app while the first one runs
        panel.RestartFromNotification("Teams");
        panel.Request(ActionKind.Quit, "Teams");
        panel.ConfirmPending();
        Assert.Single(transport.Sent);
        Assert.Equal(RowStatus.Working(ActionKind.Restart), panel.Rows[0].Status);
    }

    [Fact]
    public void SettingsKnowsTheConfigFileIsBroken()
    {
        var transport = new FakeTransport();
        var connection = new CoreConnection(transport);
        connection.Start();
        var settings = new SettingsViewModel(connection);
        settings.Load();
        var id = (int)transport.Sent[^1]["id"]!;
        transport.Receive($$$"""{"type":"result","id":{{{id}}},"ok":true,"config_error":"line 3: expected ]","config":{"interval_secs":10,"warn_mb":1500,"alert_mb":2500,"apps":[]}}""");
        Assert.Equal("line 3: expected ]", settings.ConfigError);

        settings.Save();
        transport.Receive($$"""{"type":"result","id":{{(int)transport.Sent[^1]["id"]!}},"ok":true,"backup":"C:\\x\\config.toml.bak"}""");
        Assert.Null(settings.ConfigError);
        Assert.Equal(@"C:\x\config.toml.bak", settings.Backup);
    }

    [Fact]
    public void AFailedLoadIsALoadErrorNotASaveError()
    {
        var transport = new FakeTransport();
        var settings = new SettingsViewModel(new CoreConnection(transport)); // core never started
        settings.Load();
        Assert.Equal("Monitor stopped", settings.LoadError);
        Assert.Null(settings.Error);
        Assert.Null(settings.Draft);

        settings.Retry();
        Assert.Equal("Monitor stopped", settings.LoadError);
    }

    [Fact]
    public void CoreRunsInTheUILanguage()
    {
        Assert.Equal("--serve --lang vi", ProcessTransport.Arguments("vi-VN"));
        Assert.Equal("--serve --lang en", ProcessTransport.Arguments("en-US"));
    }
}
