import AppKit
import SwiftUI

struct PanelView: View {
    @ObservedObject var panel: PanelModel
    @Environment(\.openSettings) private var openSettings
    @StateObject private var showNotRunning = LocalState(false)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let error = panel.configError {
                Label(L10n.text(.stateConfigError, error), systemImage: "exclamationmark.triangle.fill")
                    .font(.caption)
                    .foregroundStyle(.orange)
                    .padding(12)
                Divider()
            }
            content
            Divider()
            footer
        }
        .frame(width: 340)
    }

    @ViewBuilder private var content: some View {
        switch panel.state {
        case .starting:
            HStack(spacing: 8) {
                ProgressView().controlSize(.small)
                Text(L10n.text(.stateStarting)).foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, minHeight: 80)
        case .stopped(let reason):
            VStack(spacing: 8) {
                Image(systemName: "exclamationmark.triangle").font(.title2).foregroundStyle(.orange)
                Text(L10n.text(.stateStopped)).font(.headline)
                Text(reason).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
                Button(L10n.text(.stateRetry)) { panel.retry() }
            }
            .padding(16)
            .frame(maxWidth: .infinity)
        case .running:
            running
        }
    }

    @ViewBuilder private var running: some View {
        if let heaviest = panel.heaviest {
            header(heaviest)
            Divider()
        }
        if panel.rows.isEmpty {
            Text(L10n.text(.panelNothingRunning))
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, minHeight: 60)
        } else {
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(panel.rows) { app in
                        AppRow(app: app, panel: panel)
                        if app.id != panel.rows.last?.id { Divider().padding(.leading, 12) }
                    }
                }
            }
            .frame(maxHeight: 420)
            .fixedSize(horizontal: false, vertical: true)
        }
        if !panel.notRunning.isEmpty {
            Divider()
            DisclosureGroup(L10n.text(.panelNotRunning, panel.notRunning.count), isExpanded: $showNotRunning.value) {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(panel.notRunning) { Text($0.name).foregroundStyle(.secondary) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 4)
            }
            .font(.callout)
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
        }
    }

    private func header(_ app: AppSnapshot) -> some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 2) {
                Text(L10n.text(.panelHeaviest)).font(.caption).foregroundStyle(.secondary)
                Text(app.name).font(.headline)
            }
            Spacer()
            VStack(alignment: .trailing, spacing: 2) {
                Text(app.level.label).font(.caption).foregroundStyle(app.level.panelColor)
                Text(formatMemory(app.memBytes)).font(.title2.weight(.semibold)).monospacedDigit()
            }
        }
        .padding(12)
    }

    private var footer: some View {
        HStack {
            Button(L10n.text(.footerSettings)) {
                NSApp.activate(ignoringOtherApps: true)
                openSettings()
            }
            Spacer()
            Button(L10n.text(.footerQuit)) { NSApp.terminate(nil) }
        }
        .buttonStyle(.borderless)
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}

struct AppRow: View {
    let app: AppSnapshot
    @ObservedObject var panel: PanelModel

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(app.name).font(.body.weight(.medium)).lineLimit(1)
                Spacer()
                Text(formatMemory(app.memBytes)).monospacedDigit()
            }
            MemoryBar(fraction: app.barFraction, color: app.level.panelColor)
                .accessibilityLabel(app.level.label)
            HStack {
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .monospacedDigit()
                Spacer()
                trailing
            }
            .frame(minHeight: 22)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    private var detail: String {
        let cpu = String(format: "%.0f%%", app.cpuPct)
        return app.processes == 1 ? L10n.text(.rowDetailOne, cpu) : L10n.text(.rowDetail, cpu, app.processes)
    }

    @ViewBuilder private var trailing: some View {
        if let pending = panel.pending, pending.app == app.name {
            Text(L10n.text(pending.kind == .restart ? .confirmRestart : .confirmQuit, app.name))
                .font(.caption.weight(.semibold))
                .lineLimit(1)
                .help(L10n.text(.confirmHint))
            Button(L10n.text(.actionCancel)) { panel.cancelPending() }
                .controlSize(.small)
            Button(L10n.text(pending.kind == .restart ? .actionRestart : .actionQuit)) { panel.confirmPending() }
                .controlSize(.small)
                .buttonStyle(.borderedProminent)
                .tint(pending.kind == .quit ? .red : .accentColor)
        } else if let status = panel.status(for: app.name) {
            StatusText(status: status)
        } else {
            Button { panel.request(.restart, app: app.name) } label: { Image(systemName: "arrow.clockwise") }
                .help(L10n.text(.actionRestart))
                .accessibilityLabel(L10n.text(.actionRestart))
            Button { panel.request(.quit, app: app.name) } label: { Image(systemName: "xmark.circle") }
                .help(L10n.text(.actionQuit))
                .accessibilityLabel(L10n.text(.actionQuit))
        }
    }
}

private struct StatusText: View {
    let status: RowStatus

    var body: some View {
        switch status {
        case .working(let kind):
            HStack(spacing: 4) {
                ProgressView().controlSize(.mini)
                Text(L10n.text(kind == .restart ? .rowRestarting : .rowQuitting))
            }
            .font(.caption)
        case .done(let kind):
            Label(L10n.text(kind == .restart ? .rowRestarted : .rowQuitDone), systemImage: "checkmark")
                .font(.caption)
                .foregroundStyle(.green)
        case .failed(let error):
            Text(L10n.text(.rowFailed, error))
                .font(.caption)
                .foregroundStyle(.red)
                .lineLimit(2)
                .help(error)
        }
    }
}

private struct MemoryBar: View {
    let fraction: Double
    let color: Color

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(.quaternary)
                Capsule().fill(color).frame(width: max(4, geo.size.width * fraction))
            }
        }
        .frame(height: 4)
    }
}

extension Level {
    var label: String {
        switch self {
        case .ok: L10n.text(.levelOk)
        case .warn: L10n.text(.levelWarn)
        case .alert: L10n.text(.levelAlert)
        }
    }
}

/// View-local state. `@State` is a macro in this SDK, and the Command Line Tools ship no SwiftUI macro plugin.
final class LocalState<Value>: ObservableObject {
    @Published var value: Value
    init(_ value: Value) { self.value = value }
}
