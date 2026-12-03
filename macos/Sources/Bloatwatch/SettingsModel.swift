import Foundation

/// A running executable offered in "Add from running apps", with the name and pattern it would get.
struct AppSuggestion: Identifiable, Hashable {
    var name: String
    var pattern: String
    var id: String { pattern }

    /// An app bundle matches on its outermost `Name.app/`, so its helpers count too; anything else on its full path.
    init(exePath: String) {
        if let range = exePath.range(of: ".app/") {
            let bundle = exePath[..<range.lowerBound].split(separator: "/").last.map(String.init) ?? exePath
            name = bundle
            pattern = bundle + ".app/"
        } else {
            name = (exePath as NSString).lastPathComponent
            pattern = exePath
        }
    }

    static func list(from paths: [String]) -> [AppSuggestion] {
        Array(Set(paths.map(AppSuggestion.init))).sorted {
            $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
        }
    }
}

/// The Settings window's editable copy of the core's config, saved back through `save_config`.
@MainActor
final class SettingsModel: ObservableObject {
    @Published var draft: CoreConfig?
    @Published var selection: AppConfig.ID?
    @Published private(set) var original: CoreConfig?
    @Published private(set) var error: String?
    @Published private(set) var isSaving = false
    @Published private(set) var savedAt: Date?
    @Published private(set) var suggestions: [AppSuggestion] = []
    /// config.toml couldn't be read, so the draft holds the defaults; saving replaces the file (kept as a backup).
    @Published private(set) var configError: String?
    @Published private(set) var backup: String?

    private let connection: CoreConnection

    init(connection: CoreConnection) {
        self.connection = connection
    }

    var isDirty: Bool { draft != original }

    func load() {
        error = nil
        connection.request("get_config") { [weak self] reply in
            guard let self else { return }
            if reply.ok, let config = reply.config {
                self.original = config
                self.draft = config
                self.selection = config.apps.first?.id
                self.configError = reply.configError
            } else {
                self.error = reply.error
            }
        }
    }

    func revert() {
        draft = original
        error = nil
    }

    func save() {
        guard var draft else { return }
        // The editor keeps blank lines while typing; they are never patterns
        for i in draft.apps.indices {
            draft.apps[i].patterns.removeAll { $0.trimmingCharacters(in: .whitespaces).isEmpty }
        }
        self.draft = draft
        guard let object = Self.jsonObject(draft) else { return }
        isSaving = true
        error = nil
        connection.request("save_config", ["config": object]) { [weak self] reply in
            guard let self else { return }
            self.isSaving = false
            if reply.ok {
                self.original = draft
                self.savedAt = Date()
                self.configError = nil
                self.backup = reply.backup
            } else {
                self.error = reply.error ?? ""
            }
        }
    }

    func loadSuggestions() {
        connection.request("running_processes") { [weak self] reply in
            self?.suggestions = AppSuggestion.list(from: reply.processes ?? [])
        }
    }

    func add(_ suggestion: AppSuggestion) {
        append(AppConfig(name: uniqueName(suggestion.name), patterns: [suggestion.pattern]))
    }

    func addBlank() {
        append(AppConfig(name: uniqueName(L10n.text(.settingsNewApp)), patterns: []))
    }

    func remove(_ id: AppConfig.ID) {
        draft?.apps.removeAll { $0.id == id }
        if selection == id { selection = draft?.apps.first?.id }
    }

    private func append(_ app: AppConfig) {
        draft?.apps.append(app)
        selection = app.id
    }

    private func uniqueName(_ base: String) -> String {
        let taken = Set((draft?.apps ?? []).map { $0.name.lowercased() })
        var name = base
        var n = 2
        while taken.contains(name.lowercased()) {
            name = "\(base) \(n)"
            n += 1
        }
        return name
    }

    private static func jsonObject(_ config: CoreConfig) -> Any? {
        guard let data = try? JSONEncoder().encode(config) else { return nil }
        return try? JSONSerialization.jsonObject(with: data)
    }
}
