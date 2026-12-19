import Foundation
import SwiftUI

enum ActionKind: String {
    case restart, quit
}

struct PendingAction: Equatable {
    var kind: ActionKind
    var app: String
}

enum RowStatus: Equatable {
    case working(ActionKind)
    case done(ActionKind)
    case failed(String)
}

enum PanelState: Equatable {
    case starting
    case running
    case stopped(String)
}

protocol AlertNotifier: AnyObject {
    func postAlert(for app: AppSnapshot)
}

/// What the menu bar item and its panel show, fed by the core's snapshots.
@MainActor
final class PanelModel: ObservableObject {
    @Published private(set) var state: PanelState = .starting
    @Published private(set) var apps: [AppSnapshot] = []
    @Published private(set) var heaviest: AppSnapshot?
    @Published private(set) var configError: String?
    @Published private(set) var pending: PendingAction?
    @Published private var statuses: [String: RowStatus] = [:]

    let connection: CoreConnection
    private let notifier: AlertNotifier?
    private var lastLevels: [String: Level] = [:]
    private var statusTokens: [String: Int] = [:]

    init(connection: CoreConnection, notifier: AlertNotifier?) {
        self.connection = connection
        self.notifier = notifier
        connection.onSnapshot = { [weak self] apps, heaviest in self?.apply(apps, heaviest: heaviest) }
        connection.onConfigError = { [weak self] error in self?.configError = error }
        connection.onExit = { [weak self] reason in self?.stopped(reason ?? L10n.text(.stateStopped)) }
    }

    var rows: [AppSnapshot] { apps.filter(\.running).sorted { $0.memBytes > $1.memBytes } }
    var notRunning: [AppSnapshot] { apps.filter { !$0.running } }
    var menuBarTitle: String { heaviest.map { formatMemory($0.memBytes) } ?? "—" }
    var menuBarLevel: Level { heaviest?.level ?? .ok }

    func start() {
        state = .starting
        configError = nil
        do {
            try connection.start()
        } catch {
            state = .stopped(error.localizedDescription)
        }
    }

    func retry() {
        connection.stop()
        start()
    }

    func status(for app: String) -> RowStatus? { statuses[app] }

    func request(_ kind: ActionKind, app: String) {
        pending = PendingAction(kind: kind, app: app)
    }

    func cancelPending() {
        pending = nil
    }

    func confirmPending() {
        guard let action = pending else { return }
        pending = nil
        send(action)
    }

    /// The notification's Restart button: the click is the request, so nothing more is asked.
    func restartFromNotification(app: String) {
        send(PendingAction(kind: .restart, app: app))
    }

    private func send(_ action: PendingAction) {
        // One action per app at a time (the core refuses a second one too)
        if case .working = statuses[action.app] { return }
        setStatus(.working(action.kind), for: action.app)
        connection.request(action.kind.rawValue, ["app": action.app]) { [weak self] reply in
            self?.setStatus(reply.ok ? .done(action.kind) : .failed(reply.error ?? ""), for: action.app)
        }
    }

    private func setStatus(_ status: RowStatus, for app: String) {
        let token = (statusTokens[app] ?? 0) + 1
        statusTokens[app] = token
        statuses[app] = status
        if case .working = status { return }
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(6))
            guard let self, self.statusTokens[app] == token else { return }
            self.statuses[app] = nil
        }
    }

    private func apply(_ snapshot: [AppSnapshot], heaviest index: Int?) {
        state = .running
        apps = snapshot
        heaviest = index.flatMap { snapshot.indices.contains($0) ? snapshot[$0] : nil }.flatMap { $0.running ? $0 : nil }
        for app in snapshot {
            let level = app.running ? app.level : .ok
            if level == .alert && lastLevels[app.name] != .alert {
                notifier?.postAlert(for: app)
            }
            lastLevels[app.name] = level
        }
    }

    private func stopped(_ reason: String) {
        state = .stopped(reason)
        apps = []
        heaviest = nil
        pending = nil
    }
}

extension Level {
    var color: Color {
        switch self {
        case .ok: .green
        case .warn: .orange
        case .alert: .red
        }
    }

    var panelColor: Color {
        switch self {
        case .ok: .mint
        case .warn: .yellow
        case .alert: .pink
        }
    }
}
