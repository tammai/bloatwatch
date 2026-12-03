import Foundation

/// Every UI string's key; both tables in Resources must hold each one (LocalizationTests).
enum L: String, CaseIterable {
    case panelHeaviest = "panel.heaviest"
    case panelNothingRunning = "panel.nothingRunning"
    case panelNotRunning = "panel.notRunning"
    case rowDetail = "row.detail"
    case rowDetailOne = "row.detailOne"
    case rowRestarting = "row.restarting"
    case rowQuitting = "row.quitting"
    case rowRestarted = "row.restarted"
    case rowQuitDone = "row.quitDone"
    case rowFailed = "row.failed"
    case actionRestart = "action.restart"
    case actionQuit = "action.quit"
    case actionCancel = "action.cancel"
    case confirmRestart = "confirm.restart"
    case confirmQuit = "confirm.quit"
    case confirmHint = "confirm.hint"
    case levelOk = "level.ok"
    case levelWarn = "level.warn"
    case levelAlert = "level.alert"
    case stateStarting = "state.starting"
    case stateStopped = "state.stopped"
    case stateRetry = "state.retry"
    case stateCoreMissing = "state.coreMissing"
    case stateConfigError = "state.configError"
    case footerSettings = "footer.settings"
    case footerQuit = "footer.quit"
    case settingsGeneral = "settings.general"
    case settingsApps = "settings.apps"
    case settingsInterval = "settings.interval"
    case settingsSeconds = "settings.seconds"
    case settingsWarn = "settings.warn"
    case settingsAlert = "settings.alert"
    case settingsThresholdsHint = "settings.thresholdsHint"
    case settingsLogin = "settings.login"
    case settingsLoginFailed = "settings.loginFailed"
    case settingsSave = "settings.save"
    case settingsSaved = "settings.saved"
    case settingsRevert = "settings.revert"
    case settingsLoading = "settings.loading"
    case settingsSaveFailed = "settings.saveFailed"
    case settingsBrokenConfig = "settings.brokenConfig"
    case settingsBackup = "settings.backup"
    case settingsAddRunning = "settings.addRunning"
    case settingsAddManual = "settings.addManual"
    case settingsRemove = "settings.remove"
    case settingsName = "settings.name"
    case settingsPatterns = "settings.patterns"
    case settingsPatternsHint = "settings.patternsHint"
    case settingsCustomThresholds = "settings.customThresholds"
    case settingsLaunch = "settings.launch"
    case settingsLaunchHint = "settings.launchHint"
    case settingsNewApp = "settings.newApp"
    case settingsNoSelection = "settings.noSelection"
    case settingsPickTitle = "settings.pickTitle"
    case settingsPickFilter = "settings.pickFilter"
    case settingsPickEmpty = "settings.pickEmpty"
    case settingsAdd = "settings.add"
    case notifyTitle = "notify.title"
    case notifyBody = "notify.body"
}

/// Strings in the OS language when it is English or Vietnamese, else English.
enum L10n {
    static let languages = ["en", "vi"]

    /// The .app copies the string tables into Contents/Resources; `swift run` and tests use SwiftPM's resource bundle.
    static let bundle: Bundle = Bundle.main.url(forResource: "Localizable", withExtension: "strings", subdirectory: nil, localization: "en") != nil
        ? .main : .module

    static func language(for preferred: [String]) -> String {
        Bundle.preferredLocalizations(from: languages, forPreferences: preferred).first ?? "en"
    }

    static let current = language(for: Locale.preferredLanguages)

    private static var tables: [String: [String: String]] = [:]
    private static let lock = NSLock()

    private static func table(_ language: String) -> [String: String] {
        lock.lock()
        defer { lock.unlock() }
        if let cached = tables[language] { return cached }
        let url = bundle.url(forResource: "Localizable", withExtension: "strings", subdirectory: nil, localization: language)
        let table = url.flatMap { NSDictionary(contentsOf: $0) as? [String: String] } ?? [:]
        tables[language] = table
        return table
    }

    static func text(_ key: L, language: String = current, _ args: CVarArg...) -> String {
        let format = table(language)[key.rawValue] ?? table("en")[key.rawValue] ?? key.rawValue
        return args.isEmpty ? format : String(format: format, locale: Locale(identifier: language), arguments: args)
    }
}
