using Bloatwatch.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Bloatwatch;

/// <summary>Settings: General (interval, thresholds, launch at sign-in) and Apps, saved through the core.
/// The controls write into the view model's draft; closing only hides the window.</summary>
public sealed partial class SettingsWindow : Window
{
    private readonly SettingsViewModel _settings;
    private bool _loading;

    public SettingsWindow(SettingsViewModel settings)
    {
        _settings = settings;
        InitializeComponent();
        Title = App.Text[S.SettingsTitle];
        SystemBackdrop = new MicaBackdrop();
        AppWindow.Resize(new Windows.Graphics.SizeInt32(900, 640));
        AppWindow.Closing += (_, e) =>
        {
            e.Cancel = true;
            AppWindow.Hide();
        };

        LoadingText.Text = App.Text[S.SettingsLoading];
        RetryButton.Content = App.Text[S.StateRetry];
        GeneralItem.Content = App.Text[S.SettingsGeneral];
        AppsItem.Content = App.Text[S.SettingsApps];
        IntervalBox.Header = App.Text[S.SettingsInterval];
        WarnBox.Header = App.Text[S.SettingsWarn];
        AlertBox.Header = App.Text[S.SettingsAlert];
        ThresholdsHint.Text = App.Text[S.SettingsThresholdsHint];
        LoginSwitch.Header = App.Text[S.SettingsLogin];
        AddRunningItem.Text = App.Text[S.SettingsAddRunning];
        AddManualItem.Text = App.Text[S.SettingsAddManual];
        ToolTipService.SetToolTip(RemoveButton, App.Text[S.SettingsRemove]);
        NoSelection.Text = App.Text[S.SettingsNoSelection];
        NameBox.Header = App.Text[S.SettingsName];
        PatternsBox.Header = App.Text[S.SettingsPatterns];
        PatternsHint.Text = App.Text[S.SettingsPatternsHint];
        CustomSwitch.Header = App.Text[S.SettingsCustomThresholds];
        AppWarnBox.Header = App.Text[S.SettingsWarn];
        AppAlertBox.Header = App.Text[S.SettingsAlert];
        LaunchBox.Header = App.Text[S.SettingsLaunch];
        LaunchHint.Text = App.Text[S.SettingsLaunchHint];
        RevertButton.Content = App.Text[S.SettingsRevert];
        SaveButton.Content = App.Text[S.SettingsSave];
        Nav.SelectedItem = GeneralItem;

        settings.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is nameof(SettingsViewModel.Draft) or nameof(SettingsViewModel.LoadError)
                or nameof(SettingsViewModel.ConfigError)) LoadDraft();
            else if (e.PropertyName == nameof(SettingsViewModel.Selected)) LoadSelected();
            RefreshBar();
        };
    }

    public void ShowAndLoad()
    {
        if (!_settings.IsDirty) _settings.Load();
        _loading = true;
        LoginSwitch.IsOn = LoginItem.IsEnabled;
        _loading = false;
        Activate();
    }

    private void LoadDraft()
    {
        var draft = _settings.Draft;
        var loadError = _settings.LoadError;
        LoadingText.Visibility = Ui.Visible(draft is null && loadError is null);
        LoadErrorPanel.Visibility = Ui.Visible(draft is null && loadError is not null);
        LoadErrorText.Text = loadError ?? "";
        Nav.Visibility = Ui.Visible(draft is not null);
        BrokenConfigBar.IsOpen = draft is not null && _settings.ConfigError is not null;
        BrokenConfigBar.Message = _settings.ConfigError is { } broken ? App.Text.Format(S.SettingsBrokenConfig, broken) : "";
        if (draft is null) return;
        _loading = true;
        IntervalBox.Value = draft.IntervalSecs;
        WarnBox.Value = draft.WarnMb;
        AlertBox.Value = draft.AlertMb;
        _loading = false;
        RefreshAppsList();
        LoadSelected();
    }

    private void RefreshAppsList()
    {
        _loading = true;
        AppsList.ItemsSource = _settings.Draft?.Apps.ToList();
        AppsList.SelectedItem = _settings.Selected;
        _loading = false;
    }

    private void LoadSelected()
    {
        var app = _settings.Selected;
        AppEditor.Visibility = Ui.Visible(app is not null);
        NoSelection.Visibility = Ui.Visible(app is null);
        RemoveButton.IsEnabled = app is not null;
        if (!ReferenceEquals(AppsList.SelectedItem, app))
        {
            _loading = true;
            AppsList.SelectedItem = app;
            _loading = false;
        }
        if (app is null) return;
        _loading = true;
        NameBox.Text = app.Name;
        PatternsBox.Text = app.PatternsText.Replace("\n", "\r");
        var custom = app.WarnMb is not null || app.AlertMb is not null;
        CustomSwitch.IsOn = custom;
        AppWarnBox.Visibility = AppAlertBox.Visibility = Ui.Visible(custom);
        AppWarnBox.Value = app.WarnMb ?? _settings.Draft!.WarnMb;
        AppAlertBox.Value = app.AlertMb ?? _settings.Draft!.AlertMb;
        LaunchBox.Text = app.LaunchWindows ?? "";
        _loading = false;
    }

    private void RefreshBar()
    {
        SaveButton.IsEnabled = RevertButton.IsEnabled = _settings.IsDirty && !_settings.IsSaving;
        SavingRing.IsActive = _settings.IsSaving;
        if (_settings.Error is { } error)
        {
            StatusText.Text = App.Text.Format(S.SettingsSaveFailed, error);
            StatusText.Foreground = (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"];
        }
        else
        {
            StatusText.Text = _settings.SavedAt is null || _settings.IsDirty ? ""
                : _settings.Backup is { } backup ? App.Text.Format(S.SettingsBackup, backup) : App.Text[S.SettingsSaved];
            StatusText.Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"];
        }
    }

    private void OnNavigate(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        var apps = ReferenceEquals(args.SelectedItem, AppsItem);
        GeneralPage.Visibility = Ui.Visible(!apps);
        AppsPage.Visibility = Ui.Visible(apps);
    }

    private static ulong? Whole(NumberBox box) =>
        double.IsNaN(box.Value) || box.Value < 1 ? null : (ulong)Math.Round(box.Value);

    private void OnGeneralChanged(NumberBox sender, NumberBoxValueChangedEventArgs args)
    {
        if (_loading || _settings.Draft is not { } draft) return;
        if (Whole(IntervalBox) is { } interval) draft.IntervalSecs = interval;
        if (Whole(WarnBox) is { } warn) draft.WarnMb = warn;
        if (Whole(AlertBox) is { } alert) draft.AlertMb = alert;
        _settings.Edited();
    }

    private void OnLoginToggled(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        try
        {
            LoginItem.Set(LoginSwitch.IsOn);
            LoginError.Visibility = Visibility.Collapsed;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            LoginError.Text = App.Text.Format(S.SettingsLoginFailed, ex.Message);
            LoginError.Visibility = Visibility.Visible;
            _loading = true;
            LoginSwitch.IsOn = LoginItem.IsEnabled;
            _loading = false;
        }
    }

    private void OnAppSelected(object sender, SelectionChangedEventArgs e)
    {
        if (!_loading) _settings.Selected = AppsList.SelectedItem as AppConfig;
    }

    private void OnAppEdited(object sender, RoutedEventArgs e)
    {
        if (_loading || _settings.Selected is not { } app) return;
        app.Name = NameBox.Text;
        app.PatternsText = PatternsBox.Text;
        app.LaunchWindows = string.IsNullOrWhiteSpace(LaunchBox.Text) ? null : LaunchBox.Text;
        _settings.Edited();
    }

    private void OnNameCommitted(object sender, RoutedEventArgs e) => RefreshAppsList();

    private void OnCustomToggled(object sender, RoutedEventArgs e)
    {
        if (_loading || _settings.Selected is not { } app || _settings.Draft is not { } draft) return;
        app.WarnMb = CustomSwitch.IsOn ? draft.WarnMb : null;
        app.AlertMb = CustomSwitch.IsOn ? draft.AlertMb : null;
        LoadSelected();
        _settings.Edited();
    }

    private void OnAppNumberChanged(NumberBox sender, NumberBoxValueChangedEventArgs args)
    {
        if (_loading || _settings.Selected is not { } app || !CustomSwitch.IsOn) return;
        if (Whole(AppWarnBox) is { } warn) app.WarnMb = warn;
        if (Whole(AppAlertBox) is { } alert) app.AlertMb = alert;
        _settings.Edited();
    }

    private async void OnAddRunning(object sender, RoutedEventArgs e)
    {
        _settings.LoadSuggestions();
        var filter = new TextBox { PlaceholderText = App.Text[S.SettingsPickFilter] };
        var list = new ListView { ItemsSource = _settings.Suggestions, DisplayMemberPath = nameof(AppSuggestion.Name), Height = 300 };
        var empty = new TextBlock { Text = App.Text[S.SettingsPickEmpty], Visibility = Visibility.Collapsed };
        filter.TextChanged += (_, _) =>
        {
            var shown = _settings.Suggestions
                .Where(s => s.Name.Contains(filter.Text, StringComparison.CurrentCultureIgnoreCase)
                         || s.Pattern.Contains(filter.Text, StringComparison.CurrentCultureIgnoreCase))
                .ToList();
            list.ItemsSource = shown;
            empty.Visibility = Ui.Visible(shown.Count == 0);
        };
        var dialog = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = App.Text[S.SettingsPickTitle],
            Content = new StackPanel { Spacing = 8, Width = 400, Children = { filter, list, empty } },
            PrimaryButtonText = App.Text[S.SettingsAdd],
            CloseButtonText = App.Text[S.ActionCancel],
            DefaultButton = ContentDialogButton.Primary,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary && list.SelectedItem is AppSuggestion suggestion)
        {
            _settings.Add(suggestion);
            RefreshAppsList();
            LoadSelected();
        }
    }

    private void OnAddManual(object sender, RoutedEventArgs e)
    {
        _settings.AddBlank();
        RefreshAppsList();
        LoadSelected();
        NameBox.Focus(FocusState.Programmatic);
    }

    private void OnRemove(object sender, RoutedEventArgs e)
    {
        if (_settings.Selected is not { } app) return;
        _settings.Remove(app);
        RefreshAppsList();
        LoadSelected();
    }

    private void OnRevert(object sender, RoutedEventArgs e) => _settings.Revert();
    private void OnRetry(object sender, RoutedEventArgs e) => _settings.Retry();

    private void OnSave(object sender, RoutedEventArgs e)
    {
        _settings.Save();
        LoadSelected();
    }
}
