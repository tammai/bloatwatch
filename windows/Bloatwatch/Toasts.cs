using Bloatwatch.Core;
using Microsoft.UI.Dispatching;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;

namespace Bloatwatch;

/// <summary>Alert toasts with a Restart button; the click is the request, so it restarts without asking.</summary>
public sealed class Toasts : IAlertNotifier
{
    private readonly DispatcherQueue _dispatcher;
    private readonly bool _registered;

    public event Action<string>? Restart;

    public Toasts(DispatcherQueue dispatcher)
    {
        _dispatcher = dispatcher;
        var manager = AppNotificationManager.Default;
        manager.NotificationInvoked += OnInvoked;
        try
        {
            manager.Register();
            _registered = true;
        }
        catch (Exception e)
        {
            // Notifications turned off by policy or an App SDK runtime without them: the tray still shows levels
            System.Diagnostics.Debug.WriteLine($"toasts unavailable: {e.Message}");
        }
    }

    public void PostAlert(AppSnapshot app)
    {
        if (!_registered) return;
        var toast = new AppNotificationBuilder()
            .AddText(App.Text.Format(S.NotifyTitle, app.Name))
            .AddText(App.Text.Format(S.NotifyBody, Wire.FormatMemory(app.MemBytes), Wire.FormatMemory(app.AlertMb * 1024 * 1024)))
            .AddButton(new AppNotificationButton(App.Text[S.ActionRestart])
                .AddArgument("action", "restart")
                .AddArgument("app", app.Name))
            .BuildNotification();
        AppNotificationManager.Default.Show(toast);
    }

    public void Unregister()
    {
        if (_registered) AppNotificationManager.Default.Unregister();
    }

    private void OnInvoked(AppNotificationManager sender, AppNotificationActivatedEventArgs args)
    {
        if (args.Arguments.TryGetValue("action", out var action) && action == "restart"
            && args.Arguments.TryGetValue("app", out var app))
            _dispatcher.TryEnqueue(() => Restart?.Invoke(app));
    }
}
