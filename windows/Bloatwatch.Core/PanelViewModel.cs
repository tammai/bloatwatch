using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Globalization;
using System.Runtime.CompilerServices;
using System.Text.Json.Nodes;

namespace Bloatwatch.Core;

public enum ActionKind { Restart, Quit }

public sealed record PendingAction(ActionKind Kind, string App);

public enum RowStatusKind { Working, Done, Failed }

public sealed record RowStatus(RowStatusKind Kind, ActionKind Action = ActionKind.Restart, string? Error = null)
{
    public static RowStatus Working(ActionKind action) => new(RowStatusKind.Working, action);
    public static RowStatus Done(ActionKind action) => new(RowStatusKind.Done, action);
    public static RowStatus Failed(string error) => new(RowStatusKind.Failed, Error: error);
}

public enum PanelState { Starting, Running, Stopped }

public interface IAlertNotifier
{
    void PostAlert(AppSnapshot app);
}

public abstract class Observable : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    protected bool Set<T>(ref T field, T value, [CallerMemberName] string? name = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return false;
        field = value;
        Raise(name);
        return true;
    }

    protected void Raise([CallerMemberName] string? name = null) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

/// <summary>One running app in the flyout, updated in place each snapshot.</summary>
public sealed class AppRow : Observable
{
    private readonly Strings _s;
    private AppSnapshot _app;
    private RowStatus? _status;
    private PendingAction? _pending;

    internal AppRow(AppSnapshot app, Strings strings)
    {
        _app = app;
        _s = strings;
    }

    public string Name => _app.Name;
    public ulong MemBytes => _app.MemBytes;
    public double CpuPct => _app.CpuPct;
    public int Processes => _app.Processes;
    public Level Level => _app.Level;
    public string MemoryText => Wire.FormatMemory(_app.MemBytes);

    /// <summary>RAM as a share of the alert threshold, for the row's bar.</summary>
    public double BarFraction => _app.AlertMb == 0 ? 0 : Math.Min(1, _app.MemBytes / (_app.AlertMb * 1024.0 * 1024.0));
    public double BarPercent => BarFraction * 100;

    public string DetailText
    {
        get
        {
            var cpu = _app.CpuPct.ToString("0", CultureInfo.InvariantCulture) + "%";
            return _app.Processes == 1 ? _s.Format(S.RowDetailOne, cpu) : _s.Format(S.RowDetail, cpu, _app.Processes);
        }
    }

    public RowStatus? Status
    {
        get => _status;
        internal set { if (Set(ref _status, value)) { Raise(nameof(StatusText)); RaiseMode(); } }
    }

    public string StatusText => _status switch
    {
        { Kind: RowStatusKind.Working } s => _s[s.Action == ActionKind.Restart ? S.RowRestarting : S.RowQuitting],
        { Kind: RowStatusKind.Done } s => _s[s.Action == ActionKind.Restart ? S.RowRestarted : S.RowQuitDone],
        { Kind: RowStatusKind.Failed } s => _s.Format(S.RowFailed, s.Error ?? ""),
        _ => "",
    };

    internal PendingAction? Pending
    {
        set
        {
            if (!Set(ref _pending, value)) return;
            Raise(nameof(ConfirmText));
            Raise(nameof(ConfirmButtonText));
            Raise(nameof(IsConfirmingQuit));
            RaiseMode();
        }
    }

    public bool IsConfirming => _pending is not null;
    public bool IsConfirmingQuit => _pending?.Kind == ActionKind.Quit;
    public bool HasStatus => _pending is null && _status is not null;
    public bool ShowsActions => _pending is null && _status is null;
    public string ConfirmText => _pending is null ? "" : _s.Format(_pending.Kind == ActionKind.Restart ? S.ConfirmRestart : S.ConfirmQuit, Name);
    public string ConfirmButtonText => _s[_pending?.Kind == ActionKind.Quit ? S.ActionQuit : S.ActionRestart];

    private void RaiseMode()
    {
        Raise(nameof(IsConfirming));
        Raise(nameof(HasStatus));
        Raise(nameof(ShowsActions));
    }

    internal void Update(AppSnapshot app)
    {
        if (_app == app) return;
        _app = app;
        foreach (var name in new[] { nameof(MemBytes), nameof(CpuPct), nameof(Processes), nameof(Level), nameof(MemoryText),
                                     nameof(BarFraction), nameof(BarPercent), nameof(DetailText) })
            Raise(name);
    }
}

/// <summary>What the tray icon and its flyout show, fed by the core's snapshots.</summary>
public sealed class PanelViewModel : Observable
{
    private readonly CoreConnection _connection;
    private readonly IAlertNotifier? _notifier;
    private readonly Strings _s;
    private readonly Action<TimeSpan, Action>? _after;
    private readonly Dictionary<string, Level> _lastLevels = new();
    private readonly Dictionary<string, int> _statusTokens = new();
    private PanelState _state = PanelState.Starting;
    private string _stoppedReason = "";
    private AppSnapshot? _heaviest;
    private string? _configError;
    private PendingAction? _pending;

    /// <param name="after">Runs a callback on the UI thread after a delay; clears a row's result. Null keeps it.</param>
    public PanelViewModel(CoreConnection connection, IAlertNotifier? notifier, Strings? strings = null, Action<TimeSpan, Action>? after = null)
    {
        _connection = connection;
        _notifier = notifier;
        _s = strings ?? Strings.Keys;
        _after = after;
        connection.StoppedText = _s[S.StateStopped];
        connection.Snapshot += Apply;
        connection.ConfigError += e => ConfigError = e;
        connection.Exited += reason => Stopped(reason ?? _s[S.StateStopped]);
    }

    public CoreConnection Connection => _connection;
    public ObservableCollection<AppRow> Rows { get; } = new();
    public ObservableCollection<AppSnapshot> NotRunning { get; } = new();

    public PanelState State { get => _state; private set => Set(ref _state, value); }
    public string StoppedReason { get => _stoppedReason; private set => Set(ref _stoppedReason, value); }
    public string? ConfigError { get => _configError; private set => Set(ref _configError, value); }
    public PendingAction? Pending => _pending;

    public AppSnapshot? Heaviest
    {
        get => _heaviest;
        private set
        {
            if (!Set(ref _heaviest, value)) return;
            Raise(nameof(TrayText));
            Raise(nameof(TrayLevel));
        }
    }

    public string TrayText => _heaviest is null ? "—" : Wire.FormatMemory(_heaviest.MemBytes);
    public Level TrayLevel => _heaviest?.Level ?? Level.Ok;

    public void Start()
    {
        State = PanelState.Starting;
        ConfigError = null;
        try
        {
            _connection.Start();
        }
        catch (CoreMissingException)
        {
            Stopped(_s[S.StateCoreMissing]);
        }
        catch (System.ComponentModel.Win32Exception e)
        {
            Stopped(e.Message);
        }
    }

    public void Retry()
    {
        _connection.Stop();
        Start();
    }

    public AppRow? Row(string app) => Rows.FirstOrDefault(r => r.Name == app);

    public void Request(ActionKind kind, string app) => SetPending(new PendingAction(kind, app));

    public void CancelPending() => SetPending(null);

    public void ConfirmPending()
    {
        if (_pending is not { } action) return;
        SetPending(null);
        Send(action);
    }

    /// <summary>The toast's Restart button: the click is the request, so nothing more is asked.</summary>
    public void RestartFromNotification(string app) => Send(new PendingAction(ActionKind.Restart, app));

    private void SetPending(PendingAction? action)
    {
        _pending = action;
        foreach (var row in Rows) row.Pending = action?.App == row.Name ? action : null;
        Raise(nameof(Pending));
    }

    private void Send(PendingAction action)
    {
        // One action per app at a time (the core refuses a second one too)
        if (Row(action.App)?.Status?.Kind == RowStatusKind.Working) return;
        SetStatus(action.App, RowStatus.Working(action.Kind));
        var cmd = action.Kind == ActionKind.Restart ? "restart" : "quit";
        _connection.Request(cmd, reply =>
            SetStatus(action.App, reply.Ok ? RowStatus.Done(action.Kind) : RowStatus.Failed(reply.Error ?? "")),
            new JsonObject { ["app"] = action.App });
    }

    private void SetStatus(string app, RowStatus status)
    {
        var token = _statusTokens.GetValueOrDefault(app) + 1;
        _statusTokens[app] = token;
        if (Row(app) is { } row) row.Status = status;
        if (status.Kind == RowStatusKind.Working || _after is null) return;
        _after(TimeSpan.FromSeconds(6), () =>
        {
            if (_statusTokens.GetValueOrDefault(app) == token && Row(app) is { } r) r.Status = null;
        });
    }

    private void Apply(IReadOnlyList<AppSnapshot> apps, int? heaviest)
    {
        State = PanelState.Running;
        var running = apps.Where(a => a.Running).OrderByDescending(a => a.MemBytes).ToList();
        for (var i = Rows.Count - 1; i >= 0; i--)
            if (!running.Any(a => a.Name == Rows[i].Name)) Rows.RemoveAt(i);
        for (var i = 0; i < running.Count; i++)
        {
            var existing = Row(running[i].Name);
            if (existing is null)
            {
                var row = new AppRow(running[i], _s) { Pending = _pending?.App == running[i].Name ? _pending : null };
                Rows.Insert(i, row);
            }
            else
            {
                existing.Update(running[i]);
                var at = Rows.IndexOf(existing);
                if (at != i) Rows.Move(at, i);
            }
        }
        NotRunning.Clear();
        foreach (var app in apps.Where(a => !a.Running)) NotRunning.Add(app);

        Heaviest = heaviest is int h && h >= 0 && h < apps.Count && apps[h].Running ? apps[h] : null;
        foreach (var app in apps)
        {
            var level = app.Running ? app.Level : Level.Ok;
            if (level == Level.Alert && _lastLevels.GetValueOrDefault(app.Name) != Level.Alert)
                _notifier?.PostAlert(app);
            _lastLevels[app.Name] = level;
        }
    }

    private void Stopped(string reason)
    {
        StoppedReason = reason;
        State = PanelState.Stopped;
        Rows.Clear();
        NotRunning.Clear();
        Heaviest = null;
        SetPending(null);
    }
}
