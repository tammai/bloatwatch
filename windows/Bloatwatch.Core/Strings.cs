using System.Globalization;
using System.Xml.Linq;

namespace Bloatwatch.Core;

/// <summary>Every UI string's key; both .resw tables must hold each one (LocalizationTests).</summary>
public enum S
{
    AppName,
    PanelHeaviest, PanelNothingRunning, PanelNotRunning,
    RowDetail, RowDetailOne, RowRestarting, RowQuitting, RowRestarted, RowQuitDone, RowFailed,
    ActionRestart, ActionQuit, ActionCancel,
    ConfirmRestart, ConfirmQuit, ConfirmHint,
    LevelOk, LevelWarn, LevelAlert,
    StateStarting, StateStopped, StateRetry, StateCoreMissing, StateConfigError,
    FooterSettings, FooterQuit,
    SettingsTitle, SettingsGeneral, SettingsApps, SettingsInterval, SettingsSeconds, SettingsWarn, SettingsAlert,
    SettingsThresholdsHint, SettingsLogin, SettingsLoginFailed, SettingsSave, SettingsSaved, SettingsRevert,
    SettingsLoading, SettingsSaveFailed, SettingsBrokenConfig, SettingsBackup, SettingsAddRunning, SettingsAddManual, SettingsRemove, SettingsName,
    SettingsPatterns, SettingsPatternsHint, SettingsCustomThresholds, SettingsLaunch, SettingsLaunchHint,
    SettingsNewApp, SettingsNoSelection, SettingsPickTitle, SettingsPickFilter, SettingsPickEmpty, SettingsAdd,
    NotifyTitle, NotifyBody,
}

/// <summary>Strings from the .resw tables copied beside the app, in the OS language when it is English or
/// Vietnamese, else English. Read directly, so an unpackaged app needs no resources.pri.</summary>
public sealed class Strings
{
    private readonly Dictionary<string, string> _table;
    private readonly Dictionary<string, string> _english;
    private readonly CultureInfo _culture;

    public Strings(string dir, string language)
    {
        _culture = new CultureInfo(language);
        _english = LoadTable(Path.Combine(dir, "en-US", "Resources.resw"));
        _table = language == "en-US" ? _english : LoadTable(Path.Combine(dir, language, "Resources.resw"));
    }

    /// <summary>No tables: each string is its key's name (tests that don't check wording).</summary>
    public static Strings Keys { get; } = new();

    private Strings()
    {
        _table = _english = new();
        _culture = CultureInfo.InvariantCulture;
    }

    public static string LanguageFor(CultureInfo culture) =>
        culture.TwoLetterISOLanguageName == "vi" ? "vi-VN" : "en-US";

    public static Strings ForCurrentCulture(string dir) => new(dir, LanguageFor(CultureInfo.CurrentUICulture));

    public static Dictionary<string, string> LoadTable(string path)
    {
        if (!File.Exists(path)) return new();
        return XDocument.Load(path).Root!.Elements("data")
            .Where(d => d.Attribute("name") is not null)
            .ToDictionary(d => d.Attribute("name")!.Value, d => d.Element("value")?.Value ?? "");
    }

    public string this[S key] =>
        _table.TryGetValue(key.ToString(), out var s) || _english.TryGetValue(key.ToString(), out s) ? s : key.ToString();

    public string Format(S key, params object[] args) => string.Format(_culture, this[key], args);
}
