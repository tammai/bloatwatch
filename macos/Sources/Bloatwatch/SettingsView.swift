import SwiftUI

struct SettingsView: View {
    @ObservedObject var settings: SettingsModel

    var body: some View {
        VStack(spacing: 0) {
            if settings.draft != nil {
                if let broken = settings.configError {
                    Label(L10n.text(.settingsBrokenConfig, broken), systemImage: "exclamationmark.triangle.fill")
                        .font(.callout)
                        .foregroundStyle(.orange)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding([.horizontal, .top], 16)
                }
                TabView {
                    GeneralTab(settings: settings)
                        .tabItem { Label(L10n.text(.settingsGeneral), systemImage: "gearshape") }
                    AppsTab(settings: settings)
                        .tabItem { Label(L10n.text(.settingsApps), systemImage: "square.grid.2x2") }
                }
                .padding([.horizontal, .top], 16)
                Divider()
                bottomBar
            } else if let error = settings.error {
                VStack(spacing: 8) {
                    Text(error).foregroundStyle(.red)
                    Button(L10n.text(.stateRetry)) { settings.load() }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ProgressView(L10n.text(.settingsLoading))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(width: 640, height: 460)
        .onAppear { if !settings.isDirty || settings.draft == nil { settings.load() } }
    }

    private var bottomBar: some View {
        HStack(spacing: 12) {
            if let error = settings.error {
                Label(L10n.text(.settingsSaveFailed, error), systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
                    .lineLimit(2)
                    .textSelection(.enabled)
            } else if let saved = settings.savedAt, !settings.isDirty {
                Label(settings.backup.map { L10n.text(.settingsBackup, $0) } ?? L10n.text(.settingsSaved), systemImage: "checkmark")
                    .foregroundStyle(.secondary)
                    .id(saved)
            }
            Spacer()
            if settings.isSaving { ProgressView().controlSize(.small) }
            Button(L10n.text(.settingsRevert)) { settings.revert() }
                .disabled(!settings.isDirty || settings.isSaving)
            Button(L10n.text(.settingsSave)) { settings.save() }
                .keyboardShortcut(.defaultAction)
                .disabled(!settings.isDirty || settings.isSaving)
        }
        .font(.callout)
        .padding(12)
    }
}

private struct GeneralTab: View {
    @ObservedObject var settings: SettingsModel
    @StateObject private var launchAtLogin = LocalState(LoginItem.isEnabled)
    @StateObject private var loginError = LocalState<String?>(nil)

    var body: some View {
        Form {
            Section {
                Stepper(value: binding(\.intervalSecs), in: 1...600) {
                    LabeledContent(L10n.text(.settingsInterval), value: L10n.text(.settingsSeconds, Int(settings.draft?.intervalSecs ?? 0)))
                }
            }
            Section {
                MegabyteField(title: L10n.text(.settingsWarn), value: binding(\.warnMB))
                MegabyteField(title: L10n.text(.settingsAlert), value: binding(\.alertMB))
            } footer: {
                Text(L10n.text(.settingsThresholdsHint)).font(.caption).foregroundStyle(.secondary)
            }
            Section {
                Toggle(L10n.text(.settingsLogin), isOn: $launchAtLogin.value)
                    .onChange(of: launchAtLogin.value) { _, enabled in setLogin(enabled) }
                if let loginError = loginError.value {
                    Text(L10n.text(.settingsLoginFailed, loginError)).font(.caption).foregroundStyle(.red)
                }
            }
        }
        .formStyle(.grouped)
    }

    private func setLogin(_ enabled: Bool) {
        guard enabled != LoginItem.isEnabled else { return }
        do {
            try LoginItem.set(enabled)
            loginError.value = nil
        } catch {
            loginError.value = error.localizedDescription
            launchAtLogin.value = LoginItem.isEnabled
        }
    }

    private func binding(_ key: WritableKeyPath<CoreConfig, UInt64>) -> Binding<UInt64> {
        Binding(get: { settings.draft?[keyPath: key] ?? 0 }, set: { settings.draft?[keyPath: key] = $0 })
    }
}

private struct AppsTab: View {
    @ObservedObject var settings: SettingsModel
    @StateObject private var picking = LocalState(false)

    var body: some View {
        HStack(spacing: 0) {
            VStack(spacing: 0) {
                List(selection: $settings.selection) {
                    ForEach(settings.draft?.apps ?? []) { app in
                        Text(app.name.isEmpty ? "—" : app.name).tag(app.id)
                    }
                }
                Divider()
                HStack(spacing: 4) {
                    Menu {
                        Button(L10n.text(.settingsAddRunning)) {
                            settings.loadSuggestions()
                            picking.value = true
                        }
                        Button(L10n.text(.settingsAddManual)) { settings.addBlank() }
                    } label: {
                        Image(systemName: "plus")
                    }
                    .menuStyle(.borderlessButton)
                    .menuIndicator(.hidden)
                    .fixedSize()
                    Button {
                        if let id = settings.selection { settings.remove(id) }
                    } label: {
                        Image(systemName: "minus")
                    }
                    .buttonStyle(.borderless)
                    .disabled(settings.selection == nil)
                    .help(L10n.text(.settingsRemove))
                    Spacer()
                }
                .padding(6)
            }
            .frame(width: 190)
            .background(.background)
            Divider()
            detail
        }
        .clipShape(RoundedRectangle(cornerRadius: 6))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(.separator))
        .padding(.bottom, 12)
        .sheet(isPresented: $picking.value) {
            ProcessPicker(settings: settings, isPresented: $picking.value)
        }
    }

    @ViewBuilder private var detail: some View {
        if let index = settings.draft?.apps.firstIndex(where: { $0.id == settings.selection }) {
            AppEditor(app: Binding(
                get: { settings.draft?.apps[safe: index] ?? AppConfig(name: "", patterns: []) },
                set: { if settings.draft?.apps.indices.contains(index) == true { settings.draft?.apps[index] = $0 } }
            ), defaults: (settings.draft?.warnMB ?? 0, settings.draft?.alertMB ?? 0))
        } else {
            Text(L10n.text(.settingsNoSelection))
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

private struct AppEditor: View {
    @Binding var app: AppConfig
    let defaults: (warn: UInt64, alert: UInt64)

    var body: some View {
        Form {
            TextField(L10n.text(.settingsName), text: $app.name)
            Section {
                TextEditor(text: Binding(
                    get: { app.patterns.joined(separator: "\n") },
                    set: { app.patterns = $0.components(separatedBy: "\n") }
                ))
                .font(.body.monospaced())
                .frame(minHeight: 60)
            } header: {
                Text(L10n.text(.settingsPatterns))
            } footer: {
                Text(L10n.text(.settingsPatternsHint)).font(.caption).foregroundStyle(.secondary)
            }
            Section {
                Toggle(L10n.text(.settingsCustomThresholds), isOn: Binding(
                    get: { app.warnMB != nil || app.alertMB != nil },
                    set: { on in
                        app.warnMB = on ? defaults.warn : nil
                        app.alertMB = on ? defaults.alert : nil
                    }
                ))
                if app.warnMB != nil || app.alertMB != nil {
                    MegabyteField(title: L10n.text(.settingsWarn), value: Binding(
                        get: { app.warnMB ?? defaults.warn }, set: { app.warnMB = $0 }))
                    MegabyteField(title: L10n.text(.settingsAlert), value: Binding(
                        get: { app.alertMB ?? defaults.alert }, set: { app.alertMB = $0 }))
                }
            }
            Section {
                TextField(L10n.text(.settingsLaunch), text: Binding(
                    get: { app.launchMacos ?? "" },
                    set: { app.launchMacos = $0.isEmpty ? nil : $0 }
                ))
                .font(.body.monospaced())
            } footer: {
                Text(L10n.text(.settingsLaunchHint)).font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }
}

private struct ProcessPicker: View {
    @ObservedObject var settings: SettingsModel
    @Binding var isPresented: Bool
    @StateObject private var filter = LocalState("")
    @StateObject private var chosen = LocalState<AppSuggestion.ID?>(nil)

    private var shown: [AppSuggestion] {
        filter.value.isEmpty ? settings.suggestions : settings.suggestions.filter {
            $0.name.localizedCaseInsensitiveContains(filter.value) || $0.pattern.localizedCaseInsensitiveContains(filter.value)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L10n.text(.settingsPickTitle)).font(.headline)
            TextField(L10n.text(.settingsPickFilter), text: $filter.value)
                .textFieldStyle(.roundedBorder)
            List(shown, selection: $chosen.value) { suggestion in
                VStack(alignment: .leading, spacing: 2) {
                    Text(suggestion.name)
                    Text(suggestion.pattern).font(.caption.monospaced()).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                }
                .tag(suggestion.id)
            }
            .overlay {
                if shown.isEmpty { Text(L10n.text(.settingsPickEmpty)).foregroundStyle(.secondary) }
            }
            HStack {
                Spacer()
                Button(L10n.text(.actionCancel)) { isPresented = false }
                    .keyboardShortcut(.cancelAction)
                Button(L10n.text(.settingsAdd)) {
                    if let suggestion = shown.first(where: { $0.id == chosen.value }) { settings.add(suggestion) }
                    isPresented = false
                }
                .keyboardShortcut(.defaultAction)
                .disabled(chosen.value == nil)
            }
        }
        .padding(16)
        .frame(width: 440, height: 380)
    }
}

private struct MegabyteField: View {
    let title: String
    @Binding var value: UInt64

    var body: some View {
        LabeledContent(title) {
            HStack(spacing: 4) {
                TextField(title, value: $value, format: .number)
                    .labelsHidden()
                    .multilineTextAlignment(.trailing)
                    .frame(width: 90)
                Text("MB").foregroundStyle(.secondary)
            }
        }
    }
}

private extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}
