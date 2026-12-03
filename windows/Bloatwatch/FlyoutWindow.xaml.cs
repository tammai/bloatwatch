using System.Runtime.InteropServices;
using Bloatwatch.Core;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace Bloatwatch;

/// <summary>The tray flyout: a small borderless window above the taskbar that hides when it loses focus.</summary>
public sealed partial class FlyoutWindow : Window
{
    private const int WidthDip = 360;
    private const int HeightDip = 520;
    private const int MarginDip = 12;

    private readonly PanelViewModel _panel;
    private readonly Action _openSettings;
    private readonly Action _quit;
    private DateTime _hiddenAt;

    public static string RestartText => App.Text[S.ActionRestart];
    public static string QuitText => App.Text[S.ActionQuit];
    public static string CancelText => App.Text[S.ActionCancel];
    public static string ConfirmHint => App.Text[S.ConfirmHint];

    public FlyoutWindow(PanelViewModel panel, Action openSettings, Action quit)
    {
        _panel = panel;
        _openSettings = openSettings;
        _quit = quit;
        InitializeComponent();
        SystemBackdrop = new DesktopAcrylicBackdrop();
        AppWindow.IsShownInSwitchers = false;
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.IsResizable = false;
            presenter.IsMaximizable = false;
            presenter.IsMinimizable = false;
            presenter.IsAlwaysOnTop = true;
            presenter.SetBorderAndTitleBar(true, false);
        }
        Activated += (_, e) =>
        {
            if (e.WindowActivationState == WindowActivationState.Deactivated) HideFlyout();
        };
        // Alt+F4 hides it like a click outside; a closed window can't be shown again
        AppWindow.Closing += (_, e) =>
        {
            e.Cancel = true;
            HideFlyout();
        };

        HeaviestLabel.Text = App.Text[S.PanelHeaviest];
        StartingText.Text = App.Text[S.StateStarting];
        StoppedTitle.Text = App.Text[S.StateStopped];
        RetryButton.Content = App.Text[S.StateRetry];
        NothingRunning.Text = App.Text[S.PanelNothingRunning];
        SettingsButton.Content = App.Text[S.FooterSettings];
        QuitButton.Content = App.Text[S.FooterQuit];
        RowsList.ItemsSource = panel.Rows;
        NotRunningList.ItemsSource = panel.NotRunning;

        panel.PropertyChanged += (_, _) => Refresh();
        panel.Rows.CollectionChanged += (_, _) => Refresh();
        panel.NotRunning.CollectionChanged += (_, _) => Refresh();
        Refresh();
    }

    public void Toggle()
    {
        if (AppWindow.IsVisible) HideFlyout();
        // Clicking the tray icon first deactivates (hides) the open flyout; that click means close, not reopen
        else if (DateTime.UtcNow - _hiddenAt > TimeSpan.FromMilliseconds(300)) ShowFlyout();
    }

    public void HideFlyout()
    {
        _panel.CancelPending();
        if (!AppWindow.IsVisible) return;
        AppWindow.Hide();
        _hiddenAt = DateTime.UtcNow;
    }

    private void ShowFlyout()
    {
        var scale = GetDpiForWindow(WinRT.Interop.WindowNative.GetWindowHandle(this)) / 96.0;
        var work = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        int width = (int)(WidthDip * scale), height = (int)(HeightDip * scale), margin = (int)(MarginDip * scale);
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(
            work.X + work.Width - width - margin, work.Y + work.Height - height - margin, width, height));
        Activate();
    }

    private void Refresh()
    {
        StartingPanel.Visibility = Ui.Visible(_panel.State == PanelState.Starting);
        StoppedPanel.Visibility = Ui.Visible(_panel.State == PanelState.Stopped);
        RunningPanel.Visibility = Ui.Visible(_panel.State == PanelState.Running);
        StoppedReason.Text = _panel.StoppedReason;

        ConfigErrorBar.IsOpen = _panel.ConfigError is not null;
        ConfigErrorBar.Message = _panel.ConfigError is { } error ? App.Text.Format(S.StateConfigError, error) : "";

        Header.Visibility = Ui.Visible(_panel.State == PanelState.Running && _panel.Heaviest is not null);
        if (_panel.Heaviest is { } heaviest)
        {
            HeaviestName.Text = heaviest.Name;
            HeaviestMemory.Text = Wire.FormatMemory(heaviest.MemBytes);
            HeaviestLevel.Text = Ui.LevelText(heaviest.Level);
            HeaviestLevel.Foreground = Ui.LevelBrush(heaviest.Level);
        }
        NothingRunning.Visibility = Ui.Visible(_panel.Rows.Count == 0);
        NotRunningExpander.Visibility = Ui.Visible(_panel.NotRunning.Count > 0);
        NotRunningExpander.Header = App.Text.Format(S.PanelNotRunning, _panel.NotRunning.Count);
    }

    private static AppRow? RowOf(object sender) => (sender as FrameworkElement)?.DataContext as AppRow;

    private void OnRestart(object sender, RoutedEventArgs e)
    {
        if (RowOf(sender) is { } row) _panel.Request(ActionKind.Restart, row.Name);
    }

    private void OnQuit(object sender, RoutedEventArgs e)
    {
        if (RowOf(sender) is { } row) _panel.Request(ActionKind.Quit, row.Name);
    }

    private void OnCancel(object sender, RoutedEventArgs e) => _panel.CancelPending();
    private void OnConfirm(object sender, RoutedEventArgs e) => _panel.ConfirmPending();
    private void OnRetry(object sender, RoutedEventArgs e) => _panel.Retry();
    private void OnSettings(object sender, RoutedEventArgs e) => _openSettings();
    private void OnQuitApp(object sender, RoutedEventArgs e) => _quit();

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);
}
