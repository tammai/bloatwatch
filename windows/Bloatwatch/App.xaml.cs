using System.ComponentModel;
using System.Windows.Input;
using Bloatwatch.Core;
using H.NotifyIcon;
using Microsoft.UI;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Bloatwatch;

public partial class App : Application
{
    public static Strings Text { get; private set; } = Strings.Keys;

    private DispatcherQueue _dispatcher = null!;
    private PanelViewModel _panel = null!;
    private SettingsViewModel _settings = null!;
    private Toasts _toasts = null!;
    private TaskbarIcon _tray = null!;
    private FlyoutWindow? _flyout;
    private SettingsWindow? _settingsWindow;
    private Mutex? _single;
    private readonly HashSet<DispatcherQueueTimer> _timers = new();

    public App()
    {
        InitializeComponent();
        // A tray app: hiding or closing its windows must never end the process
        DispatcherShutdownMode = DispatcherShutdownMode.OnExplicitShutdown;
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        // One tray icon per user session: a second launch just exits
        _single = new Mutex(true, @"Local\bloatwatch-tray", out var first);
        if (!first)
        {
            Exit();
            return;
        }
        _dispatcher = DispatcherQueue.GetForCurrentThread();
        Text = Strings.ForCurrentCulture(Path.Combine(AppContext.BaseDirectory, "Strings"));
        var language = Strings.LanguageFor(System.Globalization.CultureInfo.CurrentUICulture);
        var connection = new CoreConnection(new ProcessTransport(action => _dispatcher.TryEnqueue(() => action()), language));
        _toasts = new Toasts(_dispatcher);
        _panel = new PanelViewModel(connection, _toasts, Text, After);
        _toasts.Restart += app => _panel.RestartFromNotification(app);
        _settings = new SettingsViewModel(connection, Text);
        _panel.PropertyChanged += OnPanelChanged;
        CreateTray();
        _panel.Start();
    }

    private void After(TimeSpan delay, Action action)
    {
        var timer = _dispatcher.CreateTimer();
        timer.Interval = delay;
        timer.IsRepeating = false;
        timer.Tick += (t, _) =>
        {
            t.Stop();
            _timers.Remove(t);
            action();
        };
        _timers.Add(timer);
        timer.Start();
    }

    private void CreateTray()
    {
        var menu = new MenuFlyout();
        // PopupMenu mode turns these into a native menu that invokes Command, not Click
        var settings = new MenuFlyoutItem { Text = Text[S.FooterSettings], Command = new Command(ShowSettings) };
        var quit = new MenuFlyoutItem { Text = Text[S.FooterQuit], Command = new Command(QuitApp) };
        menu.Items.Add(settings);
        menu.Items.Add(quit);

        _tray = new TaskbarIcon
        {
            NoLeftClickDelay = true,
            LeftClickCommand = new Command(ToggleFlyout),
            ContextMenuMode = ContextMenuMode.PopupMenu,
            ContextFlyout = menu,
        };
        UpdateTray();
        _tray.ForceCreate();
    }

    private void OnPanelChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(PanelViewModel.TrayText) or nameof(PanelViewModel.TrayLevel) or nameof(PanelViewModel.State))
            UpdateTray();
    }

    private void UpdateTray()
    {
        var stopped = _panel.State == PanelState.Stopped;
        _tray.IconSource = new GeneratedIconSource
        {
            Text = stopped ? "!" : "b",
            FontWeight = FontWeights.Bold,
            Foreground = new SolidColorBrush(Colors.White),
            Background = stopped || _panel.Heaviest is null ? new SolidColorBrush(Colors.Gray) : Ui.LevelBrush(_panel.TrayLevel),
        };
        _tray.ToolTipText = stopped
            ? $"{Text[S.AppName]} · {Text[S.StateStopped]}"
            : _panel.Heaviest is { } h ? $"{Text[S.AppName]} · {h.Name} {_panel.TrayText}" : Text[S.AppName];
    }

    private void ToggleFlyout()
    {
        _flyout ??= new FlyoutWindow(_panel, ShowSettings, QuitApp);
        _flyout.Toggle();
    }

    private void ShowSettings()
    {
        _flyout?.HideFlyout();
        _settingsWindow ??= new SettingsWindow(_settings);
        _settingsWindow.ShowAndLoad();
    }

    private void QuitApp()
    {
        _panel.Connection.Stop();
        _toasts.Unregister();
        _tray.Dispose();
        _single?.ReleaseMutex();
        Exit();
    }

    private sealed class Command(Action run) : ICommand
    {
        public event EventHandler? CanExecuteChanged { add { } remove { } }
        public bool CanExecute(object? parameter) => true;
        public void Execute(object? parameter) => run();
    }
}

/// <summary>Level colours and texts for x:Bind function bindings.</summary>
public static class Ui
{
    public static SolidColorBrush LevelBrush(Level level) => new(level switch
    {
        Level.Alert => Windows.UI.Color.FromArgb(255, 0xD1, 0x34, 0x38),
        Level.Warn => Windows.UI.Color.FromArgb(255, 0xF7, 0x63, 0x0C),
        _ => Windows.UI.Color.FromArgb(255, 0x10, 0x7C, 0x10),
    });

    public static string LevelText(Level level) => App.Text[level switch
    {
        Level.Alert => S.LevelAlert,
        Level.Warn => S.LevelWarn,
        _ => S.LevelOk,
    }];

    public static Visibility Visible(bool value) => value ? Visibility.Visible : Visibility.Collapsed;
}
