using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Bloatwatch.Core;

/// <summary>The pipe to the core: one JSON object per line each way.</summary>
public interface ICoreTransport
{
    event Action<string>? LineReceived;
    /// <summary>Raised once when the core stops, with a reason to show.</summary>
    event Action<string?>? Exited;
    void Start();
    void Stop();
    void Send(string line);
}

public sealed class CoreMissingException : Exception
{
    public CoreMissingException() : base("bloatwatch.exe not found") { }
}

/// <summary>Spawns <c>bloatwatch --serve</c>; it exits by itself when our end of stdin closes.</summary>
public sealed class ProcessTransport : ICoreTransport
{
    private readonly Action<Action> _post;
    private readonly string _language;
    private Process? _process;

    public event Action<string>? LineReceived;
    public event Action<string?>? Exited;

    /// <param name="post">Runs a callback on the UI thread; the pipe is read on a worker thread.</param>
    /// <param name="language">The UI language (en-US or vi-VN); the core's error texts follow it.</param>
    public ProcessTransport(Action<Action> post, string language)
    {
        _post = post;
        _language = language;
    }

    public static string Arguments(string language) => "--serve --lang " + (language.StartsWith("vi", StringComparison.OrdinalIgnoreCase) ? "vi" : "en");

    /// <summary>Next to the app, else <c>%BLOATWATCH_CORE%</c>, else on PATH.</summary>
    public static string? HelperPath()
    {
        var name = OperatingSystem.IsWindows() ? "bloatwatch.exe" : "bloatwatch";
        var beside = Path.Combine(AppContext.BaseDirectory, name);
        if (File.Exists(beside)) return beside;
        var env = Environment.GetEnvironmentVariable("BLOATWATCH_CORE");
        if (!string.IsNullOrEmpty(env)) return env;
        foreach (var dir in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(Path.PathSeparator))
        {
            if (dir.Length == 0) continue;
            var candidate = Path.Combine(dir, name);
            if (File.Exists(candidate)) return candidate;
        }
        return null;
    }

    public void Start()
    {
        var path = HelperPath();
        if (path is null || !File.Exists(path)) throw new CoreMissingException();
        var process = new Process
        {
            StartInfo = new ProcessStartInfo(path, Arguments(_language))
            {
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                UseShellExecute = false,
                CreateNoWindow = true,
                StandardOutputEncoding = System.Text.Encoding.UTF8,
            },
            EnableRaisingEvents = true,
        };
        process.OutputDataReceived += (_, e) =>
        {
            if (!string.IsNullOrEmpty(e.Data)) _post(() => LineReceived?.Invoke(e.Data));
        };
        process.Exited += (_, _) =>
        {
            var reason = $"exit code {process.ExitCode}";
            _post(() =>
            {
                if (!ReferenceEquals(_process, process)) return;
                _process = null;
                Exited?.Invoke(reason);
            });
        };
        process.Start();
        process.StandardInput.AutoFlush = true;
        process.BeginOutputReadLine();
        _process = process;
    }

    public void Stop()
    {
        var process = _process;
        _process = null;
        if (process is null) return;
        // Closing stdin is the core's signal to exit; it first finishes a restart already under way
        try { process.StandardInput.Close(); } catch (IOException) { }
    }

    public void Send(string line)
    {
        try { _process?.StandardInput.WriteLine(line); }
        catch (IOException) { } // the core is gone; Exited reports it
        catch (InvalidOperationException) { }
    }
}

/// <summary>Requests with ids, replies matched by id (restart replies can come seconds later, out of order).
/// Single-threaded: the transport delivers lines on the UI thread.</summary>
public sealed class CoreConnection
{
    private readonly ICoreTransport _transport;
    private readonly Dictionary<int, Action<Reply>> _pending = new();
    private int _nextId = 1;

    public event Action<IReadOnlyList<AppSnapshot>, int?>? Snapshot;
    public event Action<string>? ConfigError;
    public event Action<string?>? Exited;
    public bool IsRunning { get; private set; }

    /// <summary>The text a reply carries when the core stopped before answering.</summary>
    public string StoppedText { get; set; } = "Monitor stopped";

    public CoreConnection(ICoreTransport transport)
    {
        _transport = transport;
        transport.LineReceived += Handle;
        transport.Exited += OnExited;
    }

    public void Start()
    {
        _transport.Start();
        IsRunning = true;
    }

    public void Stop()
    {
        _transport.Stop();
        IsRunning = false;
    }

    public void Request(string cmd, Action<Reply> reply, JsonObject? fields = null)
    {
        var id = _nextId++;
        var message = fields ?? new JsonObject();
        message["cmd"] = cmd;
        message["id"] = id;
        if (!IsRunning)
        {
            reply(new Reply(false, StoppedText));
            return;
        }
        _pending[id] = reply;
        _transport.Send(message.ToJsonString());
    }

    private void Handle(string line)
    {
        Inbound? message;
        try { message = JsonSerializer.Deserialize<Inbound>(line, Wire.Options); }
        catch (JsonException) { return; }
        if (message is null) return;
        switch (message.Type)
        {
            case "snapshot":
                Snapshot?.Invoke(message.Apps ?? new(), message.Heaviest);
                break;
            case "result":
                if (message.Id is int id && _pending.Remove(id, out var callback))
                    callback(new Reply(message.Ok ?? false, message.Error, message.Config, message.Processes,
                        message.ConfigError, message.Backup));
                break;
            case "config_error":
                ConfigError?.Invoke(message.Error ?? "");
                break;
        }
    }

    private void OnExited(string? reason)
    {
        IsRunning = false;
        var waiting = _pending.Values.ToList();
        _pending.Clear();
        foreach (var callback in waiting) callback(new Reply(false, StoppedText));
        Exited?.Invoke(reason);
    }
}
