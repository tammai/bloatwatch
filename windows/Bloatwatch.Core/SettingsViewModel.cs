using System.Collections.ObjectModel;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Bloatwatch.Core;

/// <summary>A running executable offered in "Add from running apps", with the name and pattern it would get.</summary>
public sealed record AppSuggestion
{
    public string Name { get; }
    public string Pattern { get; }

    /// <summary>Matches on <c>\name.exe</c>, the form config.example.toml uses, so any install folder counts.</summary>
    public AppSuggestion(string exePath)
    {
        var file = exePath.Split('\\', '/').Last();
        Name = file.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ? file[..^4] : file;
        Pattern = "\\" + file;
    }

    public static IReadOnlyList<AppSuggestion> List(IEnumerable<string> paths) =>
        paths.Select(p => new AppSuggestion(p))
            .DistinctBy(s => s.Pattern.ToLowerInvariant())
            .OrderBy(s => s.Name, StringComparer.CurrentCultureIgnoreCase)
            .ToList();
}

/// <summary>The Settings window's editable copy of the core's config, saved back through <c>save_config</c>.</summary>
public sealed class SettingsViewModel : Observable
{
    private readonly CoreConnection _connection;
    private readonly Strings _s;
    private string? _original;
    private CoreConfig? _draft;
    private AppConfig? _selected;
    private string? _error;
    private bool _isSaving;
    private DateTime? _savedAt;
    private string? _loadError;
    private string? _configError;
    private string? _backup;

    public SettingsViewModel(CoreConnection connection, Strings? strings = null)
    {
        _connection = connection;
        _s = strings ?? Strings.Keys;
    }

    public CoreConfig? Draft { get => _draft; private set => Set(ref _draft, value); }
    public AppConfig? Selected { get => _selected; set => Set(ref _selected, value); }
    public string? Error { get => _error; private set => Set(ref _error, value); }
    public bool IsSaving { get => _isSaving; private set => Set(ref _isSaving, value); }
    public DateTime? SavedAt { get => _savedAt; private set => Set(ref _savedAt, value); }
    /// <summary>get_config failed (for example the core is stopped); the window offers Retry.</summary>
    public string? LoadError { get => _loadError; private set => Set(ref _loadError, value); }
    /// <summary>config.toml couldn't be read, so the draft holds the defaults; saving replaces the file (kept as a backup).</summary>
    public string? ConfigError { get => _configError; private set => Set(ref _configError, value); }
    public string? Backup { get => _backup; private set => Set(ref _backup, value); }
    public ObservableCollection<AppSuggestion> Suggestions { get; } = new();

    /// <summary>Whether the draft differs from what the core last loaded or saved (compared as the JSON sent).</summary>
    public bool IsDirty => _draft is not null && Json(_draft) != _original;

    public void Load()
    {
        Error = null;
        LoadError = null;
        _connection.Request("get_config", reply =>
        {
            if (reply.Ok && reply.Config is { } config)
            {
                _original = Json(config);
                Draft = config;
                Selected = config.Apps.FirstOrDefault();
                ConfigError = reply.ConfigError;
            }
            else
            {
                LoadError = reply.Error ?? "";
            }
            Raise(nameof(IsDirty));
        });
    }

    public void Retry() => Load();

    public void Revert()
    {
        if (_original is null) return;
        Draft = JsonSerializer.Deserialize<CoreConfig>(_original, Wire.Options);
        Selected = Draft?.Apps.FirstOrDefault();
        Error = null;
        Raise(nameof(IsDirty));
    }

    public void Save()
    {
        if (_draft is not { } draft) return;
        // The text box keeps blank lines while typing; they are never patterns
        foreach (var app in draft.Apps) app.Patterns.RemoveAll(p => string.IsNullOrWhiteSpace(p));
        var sent = Json(draft);
        IsSaving = true;
        Error = null;
        _connection.Request("save_config", reply =>
        {
            IsSaving = false;
            if (reply.Ok)
            {
                _original = sent;
                SavedAt = DateTime.Now;
                ConfigError = null;
                Backup = reply.Backup;
            }
            else
            {
                Error = reply.Error ?? "";
            }
            Raise(nameof(IsDirty));
        }, new JsonObject { ["config"] = JsonNode.Parse(sent) });
    }

    public void LoadSuggestions()
    {
        _connection.Request("running_processes", reply =>
        {
            Suggestions.Clear();
            foreach (var s in AppSuggestion.List(reply.Processes ?? Array.Empty<string>())) Suggestions.Add(s);
        });
    }

    public AppConfig? Add(AppSuggestion suggestion) =>
        Append(new AppConfig { Name = UniqueName(suggestion.Name), Patterns = new() { suggestion.Pattern } });

    public AppConfig? AddBlank() => Append(new AppConfig { Name = UniqueName(_s[S.SettingsNewApp]) });

    public void Remove(AppConfig app)
    {
        if (_draft is null) return;
        _draft.Apps.Remove(app);
        if (ReferenceEquals(Selected, app)) Selected = _draft.Apps.FirstOrDefault();
        Raise(nameof(IsDirty));
    }

    /// <summary>Call after the views edit the draft in place, so Save and Revert enable.</summary>
    public void Edited() => Raise(nameof(IsDirty));

    private AppConfig? Append(AppConfig app)
    {
        if (_draft is null) return null;
        _draft.Apps.Add(app);
        Selected = app;
        Raise(nameof(IsDirty));
        return app;
    }

    private string UniqueName(string name)
    {
        var taken = (_draft?.Apps ?? new()).Select(a => a.Name.ToLowerInvariant()).ToHashSet();
        var candidate = name;
        for (var n = 2; taken.Contains(candidate.ToLowerInvariant()); n++) candidate = $"{name} {n}";
        return candidate;
    }

    private static string Json(CoreConfig config) => JsonSerializer.Serialize(config, Wire.Options);
}
