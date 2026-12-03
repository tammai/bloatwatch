using System.Globalization;
using System.Text.RegularExpressions;
using Bloatwatch.Core;
using Xunit;

namespace Bloatwatch.Tests;

public class LocalizationTests
{
    static string StringsDir => Path.Combine(AppContext.BaseDirectory, "Strings");

    static string[] Placeholders(string s) =>
        Regex.Matches(s, @"\{\d+\}").Select(m => m.Value).Order().ToArray();

    [Fact]
    public void EveryKeyHasEnglishAndVietnamese()
    {
        var en = Strings.LoadTable(Path.Combine(StringsDir, "en-US", "Resources.resw"));
        var vi = Strings.LoadTable(Path.Combine(StringsDir, "vi-VN", "Resources.resw"));
        foreach (var key in Enum.GetNames<S>())
        {
            Assert.True(en.TryGetValue(key, out var e) && e.Length > 0, $"missing in en-US: {key}");
            Assert.True(vi.TryGetValue(key, out var v) && v.Length > 0, $"missing in vi-VN: {key}");
            Assert.Equal(Placeholders(e!), Placeholders(v!));
        }
        // No stray keys nobody uses
        Assert.Equal(Enum.GetNames<S>().Order(), en.Keys.Order());
        Assert.Equal(Enum.GetNames<S>().Order(), vi.Keys.Order());
    }

    [Fact]
    public void FollowsOSLanguageWithEnglishFallback()
    {
        Assert.Equal("vi-VN", Strings.LanguageFor(new CultureInfo("vi-VN")));
        Assert.Equal("vi-VN", Strings.LanguageFor(new CultureInfo("vi")));
        Assert.Equal("en-US", Strings.LanguageFor(new CultureInfo("en-GB")));
        Assert.Equal("en-US", Strings.LanguageFor(new CultureInfo("fr-FR")));

        var vi = new Strings(StringsDir, "vi-VN");
        Assert.Equal("Khởi động lại", vi[S.ActionRestart]);
        var en = new Strings(StringsDir, "en-US");
        Assert.Equal("Not running (3)", en.Format(S.PanelNotRunning, 3));
    }
}
