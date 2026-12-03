using System.Text.Json.Nodes;
using Bloatwatch.Core;
using Xunit;

namespace Bloatwatch.Tests;

/// <summary>Records what the app sends and lets a test play the core's side of the pipe.</summary>
public sealed class FakeTransport : ICoreTransport
{
    public event Action<string>? LineReceived;
    public event Action<string?>? Exited;
    public List<JsonObject> Sent { get; } = new();
    public int Started { get; private set; }

    public void Start() => Started++;
    public void Stop() { }
    public void Send(string line) => Sent.Add(JsonNode.Parse(line)!.AsObject());

    public void Receive(string line) => LineReceived?.Invoke(line);
    public void Exit(string? reason) => Exited?.Invoke(reason);
}

public sealed class RecordingNotifier : IAlertNotifier
{
    public List<AppSnapshot> Alerts { get; } = new();
    public void PostAlert(AppSnapshot app) => Alerts.Add(app);
}

public static class Lines
{
    const ulong MB = 1024 * 1024;

    public static string Snapshot(int? heaviest, params (string Name, bool Running, ulong Mb, string Level)[] apps)
    {
        var items = new JsonArray();
        foreach (var a in apps)
        {
            items.Add(new JsonObject
            {
                ["name"] = a.Name, ["running"] = a.Running, ["mem_bytes"] = a.Mb * MB, ["cpu_pct"] = 12.5,
                ["processes"] = a.Running ? 4 : 0, ["level"] = a.Level, ["warn_mb"] = 1500, ["alert_mb"] = 2500,
            });
        }
        return new JsonObject { ["type"] = "snapshot", ["apps"] = items, ["heaviest"] = heaviest }.ToJsonString();
    }
}

public class PanelViewModelTests
{
    static (PanelViewModel, FakeTransport, RecordingNotifier) MakePanel()
    {
        var transport = new FakeTransport();
        var notifier = new RecordingNotifier();
        var panel = new PanelViewModel(new CoreConnection(transport), notifier);
        panel.Start();
        return (panel, transport, notifier);
    }

    [Fact]
    public void HeaviestAppAndSortedRows()
    {
        var (panel, transport, _) = MakePanel();
        Assert.Equal(PanelState.Starting, panel.State);

        transport.Receive(Lines.Snapshot(1,
            ("Slack", true, 800, "ok"), ("Teams", true, 2600, "alert"), ("Zoom", false, 0, "ok"), ("Chrome", true, 1700, "warn")));

        Assert.Equal(PanelState.Running, panel.State);
        Assert.Equal("Teams", panel.Heaviest?.Name);
        Assert.Equal(Level.Alert, panel.TrayLevel);
        Assert.Equal("2.5 GB", panel.TrayText);
        Assert.Equal(new[] { "Teams", "Chrome", "Slack" }, panel.Rows.Select(r => r.Name));
        Assert.Equal(new[] { "Zoom" }, panel.NotRunning.Select(r => r.Name));
        var chrome = panel.Rows[1];
        Assert.Equal(12.5, chrome.CpuPct);
        Assert.Equal(4, chrome.Processes);
        Assert.Equal(Level.Warn, chrome.Level);
        Assert.Equal(1700.0 / 2500.0, chrome.BarFraction, 3);

        // The same rows are updated in place, so a list bound to them doesn't rebuild every interval
        var teams = panel.Rows[0];
        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 2700, "alert"), ("Chrome", true, 1700, "warn")));
        Assert.Same(teams, panel.Rows[0]);
        Assert.Equal("2.6 GB", teams.MemoryText);

        transport.Receive(Lines.Snapshot(null, ("Slack", false, 0, "ok")));
        Assert.Null(panel.Heaviest);
        Assert.Empty(panel.Rows);
        Assert.Equal("—", panel.TrayText);

        // The core dies: a stopped state, never a frozen panel; Retry starts it again
        transport.Exit("exit code 101");
        Assert.Equal(PanelState.Stopped, panel.State);
        Assert.Equal("exit code 101", panel.StoppedReason);
        Assert.Empty(panel.Rows);
        panel.Retry();
        Assert.Equal(2, transport.Started);
        Assert.Equal(PanelState.Starting, panel.State);
    }

    [Fact]
    public void RestartNeedsConfirmation()
    {
        var (panel, transport, _) = MakePanel();
        transport.Receive(Lines.Snapshot(0, ("Slack", true, 800, "ok")));
        var row = panel.Rows[0];

        panel.Request(ActionKind.Restart, "Slack");
        Assert.Empty(transport.Sent);
        Assert.Equal(new PendingAction(ActionKind.Restart, "Slack"), panel.Pending);
        Assert.True(row.IsConfirming);

        panel.CancelPending();
        Assert.Null(panel.Pending);
        Assert.False(row.IsConfirming);
        Assert.Empty(transport.Sent);

        panel.Request(ActionKind.Restart, "Slack");
        panel.ConfirmPending();
        Assert.Null(panel.Pending);
        var sent = Assert.Single(transport.Sent);
        Assert.Equal("restart", (string?)sent["cmd"]);
        Assert.Equal("Slack", (string?)sent["app"]);
        var id = (int)sent["id"]!;
        Assert.Equal(RowStatus.Working(ActionKind.Restart), row.Status);

        transport.Receive($$"""{"type":"result","id":{{id + 100}},"ok":true}""");
        Assert.Equal(RowStatus.Working(ActionKind.Restart), row.Status);

        transport.Receive($$"""{"type":"result","id":{{id}},"ok":true}""");
        Assert.Equal(RowStatus.Done(ActionKind.Restart), row.Status);

        panel.Request(ActionKind.Quit, "Slack");
        panel.ConfirmPending();
        var quit = transport.Sent[^1];
        Assert.Equal("quit", (string?)quit["cmd"]);
        transport.Receive($$"""{"type":"result","id":{{(int)quit["id"]!}},"ok":false,"error":"Slack is not running"}""");
        Assert.Equal(RowStatus.Failed("Slack is not running"), row.Status);
    }

    [Fact]
    public void AlertCrossingNotifiesOnce()
    {
        var (panel, transport, notifier) = MakePanel();
        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 1600, "warn")));
        Assert.Empty(notifier.Alerts);

        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 2600, "alert")));
        Assert.Equal(new[] { "Teams" }, notifier.Alerts.Select(a => a.Name));

        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 2700, "alert")));
        Assert.Single(notifier.Alerts);

        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 1000, "ok")));
        transport.Receive(Lines.Snapshot(1, ("Slack", true, 800, "ok"), ("Teams", true, 2600, "alert")));
        Assert.Equal(2, notifier.Alerts.Count);

        // The toast's Restart button is the request: sent with no confirmation
        panel.RestartFromNotification("Teams");
        Assert.Null(panel.Pending);
        Assert.Equal("restart", (string?)transport.Sent[^1]["cmd"]);
        Assert.Equal("Teams", (string?)transport.Sent[^1]["app"]);
    }
}
