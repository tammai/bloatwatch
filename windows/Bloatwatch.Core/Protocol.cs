using System.Globalization;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Bloatwatch.Core;

// Mirrors the lines `bloatwatch --serve` writes and reads (core/src/serve.rs).

public enum Level { Ok, Warn, Alert }

public sealed record AppSnapshot(
    string Name, bool Running, ulong MemBytes, double CpuPct, int Processes, Level Level, ulong WarnMb, ulong AlertMb);

public sealed class CoreConfig
{
    public ulong IntervalSecs { get; set; }
    public ulong WarnMb { get; set; }
    public ulong AlertMb { get; set; }
    public List<AppConfig> Apps { get; set; } = new();
}

public sealed class AppConfig
{
    public string Name { get; set; } = "";
    [JsonPropertyName("match")] public List<string> Patterns { get; set; } = new();
    public ulong? WarnMb { get; set; }
    public ulong? AlertMb { get; set; }
    public string? LaunchMacos { get; set; }
    public string? LaunchWindows { get; set; }
    public string? LaunchLinux { get; set; }

    /// <summary>The patterns as one line each, for a multi-line text box.</summary>
    [JsonIgnore]
    public string PatternsText
    {
        get => string.Join("\n", Patterns);
        set => Patterns = value.Replace("\r\n", "\n").Replace('\r', '\n').Split('\n').ToList();
    }
}

/// <summary>Any line from the core; which fields are set depends on <c>type</c>.</summary>
internal sealed class Inbound
{
    public string Type { get; set; } = "";
    public int? Id { get; set; }
    public bool? Ok { get; set; }
    public string? Error { get; set; }
    public List<AppSnapshot>? Apps { get; set; }
    public int? Heaviest { get; set; }
    public CoreConfig? Config { get; set; }
    public List<string>? Processes { get; set; }
    public string? ConfigError { get; set; }
    public string? Backup { get; set; }
}

/// <param name="ConfigError">Set by get_config while config.toml can't be read and the defaults stand in for it.</param>
/// <param name="Backup">Where save_config kept the broken config.toml before replacing it.</param>
public sealed record Reply(bool Ok, string? Error = null, CoreConfig? Config = null, IReadOnlyList<string>? Processes = null,
    string? ConfigError = null, string? Backup = null);

public static class Wire
{
    public static readonly JsonSerializerOptions Options = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        Converters = { new JsonStringEnumConverter(JsonNamingPolicy.SnakeCaseLower) },
    };

    public static string FormatMemory(ulong bytes)
    {
        var mb = bytes / 1024.0 / 1024.0;
        return mb >= 1024
            ? (mb / 1024).ToString("0.0", CultureInfo.InvariantCulture) + " GB"
            : mb.ToString("0", CultureInfo.InvariantCulture) + " MB";
    }
}
