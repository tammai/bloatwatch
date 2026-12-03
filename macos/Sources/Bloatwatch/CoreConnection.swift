import Foundation

/// The pipe to the core: one JSON object per line each way.
protocol CoreTransport: AnyObject {
    var onLine: ((String) -> Void)? { get set }
    /// Called once when the core stops, with a reason to show.
    var onExit: ((String?) -> Void)? { get set }
    func start() throws
    func stop()
    func send(_ line: String)
}

enum CoreError: LocalizedError {
    case helperMissing

    var errorDescription: String? { L10n.text(.stateCoreMissing) }
}

/// Spawns `bloatwatch --serve`; it exits by itself when our end of stdin closes.
final class ProcessTransport: CoreTransport {
    var onLine: ((String) -> Void)?
    var onExit: ((String?) -> Void)?
    private var process: Process?
    private var input: FileHandle?
    private var buffer = Data()

    /// The bundled helper, else `$BLOATWATCH_CORE`, else `bloatwatch` on PATH (for `swift run`).
    static func helperURL() -> URL? {
        if let bundled = Bundle.main.url(forResource: "bloatwatch", withExtension: nil) { return bundled }
        let env = ProcessInfo.processInfo.environment
        if let path = env["BLOATWATCH_CORE"], !path.isEmpty { return URL(fileURLWithPath: path) }
        for dir in (env["PATH"] ?? "").split(separator: ":") {
            let candidate = URL(fileURLWithPath: String(dir)).appendingPathComponent("bloatwatch")
            if FileManager.default.isExecutableFile(atPath: candidate.path) { return candidate }
        }
        return nil
    }

    /// The core answers in the UI's language.
    static func arguments(language: String) -> [String] {
        ["--serve", "--lang", language]
    }

    func start() throws {
        guard let url = Self.helperURL(), FileManager.default.isExecutableFile(atPath: url.path) else {
            throw CoreError.helperMissing
        }
        let process = Process()
        process.executableURL = url
        process.arguments = Self.arguments(language: L10n.current)
        let stdin = Pipe(), stdout = Pipe()
        process.standardInput = stdin
        process.standardOutput = stdout
        buffer = Data()
        stdout.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let chunk = handle.availableData
            // Empty means EOF: without this the handler keeps firing until the termination handler runs
            if chunk.isEmpty {
                handle.readabilityHandler = nil
                return
            }
            DispatchQueue.main.async { self?.consume(chunk) }
        }
        process.terminationHandler = { [weak self] p in
            let reason = p.terminationReason == .uncaughtSignal
                ? "signal \(p.terminationStatus)" : "exit code \(p.terminationStatus)"
            DispatchQueue.main.async {
                guard let self, self.process === p else { return }
                self.process = nil
                self.input = nil
                self.onExit?(reason)
            }
        }
        try process.run()
        self.process = process
        input = stdin.fileHandleForWriting
    }

    func stop() {
        let p = process
        process = nil
        try? input?.close()
        input = nil
        p?.terminate()
    }

    func send(_ line: String) {
        try? input?.write(contentsOf: Data((line + "\n").utf8))
    }

    private func consume(_ chunk: Data) {
        buffer.append(chunk)
        while let newline = buffer.firstIndex(of: UInt8(ascii: "\n")) {
            let line = String(decoding: buffer[buffer.startIndex..<newline], as: UTF8.self)
            buffer.removeSubrange(buffer.startIndex...newline)
            if !line.isEmpty { onLine?(line) }
        }
    }
}

/// Requests with ids, replies matched by id (restart replies can come seconds later, out of order).
@MainActor
final class CoreConnection {
    private let transport: CoreTransport
    private var nextID = 1
    private var pending: [Int: (Reply) -> Void] = [:]
    var onSnapshot: (([AppSnapshot], Int?) -> Void)?
    var onConfigError: ((String) -> Void)?
    var onExit: ((String?) -> Void)?
    private(set) var isRunning = false

    init(transport: CoreTransport) {
        self.transport = transport
        transport.onLine = { [weak self] line in
            MainActor.assumeIsolated { self?.handle(line) }
        }
        transport.onExit = { [weak self] reason in
            MainActor.assumeIsolated { self?.exited(reason) }
        }
    }

    func start() throws {
        try transport.start()
        isRunning = true
    }

    func stop() {
        transport.stop()
        isRunning = false
    }

    func request(_ cmd: String, _ fields: [String: Any] = [:], reply: @escaping (Reply) -> Void) {
        let id = nextID
        nextID += 1
        var object = fields
        object["cmd"] = cmd
        object["id"] = id
        guard isRunning, let data = try? JSONSerialization.data(withJSONObject: object) else {
            reply(Reply(ok: false, error: L10n.text(.stateStopped)))
            return
        }
        pending[id] = reply
        transport.send(String(decoding: data, as: UTF8.self))
    }

    private func handle(_ line: String) {
        guard let message = try? JSONDecoder().decode(Inbound.self, from: Data(line.utf8)) else { return }
        switch message.type {
        case "snapshot":
            onSnapshot?(message.apps ?? [], message.heaviest)
        case "result":
            guard let id = message.id, let callback = pending.removeValue(forKey: id) else { return }
            callback(Reply(ok: message.ok ?? false, error: message.error, config: message.config,
                           processes: message.processes, configError: message.configError, backup: message.backup))
        case "config_error":
            onConfigError?(message.error ?? "")
        default:
            break
        }
    }

    private func exited(_ reason: String?) {
        isRunning = false
        let waiting = pending
        pending = [:]
        for callback in waiting.values {
            callback(Reply(ok: false, error: L10n.text(.stateStopped)))
        }
        onExit?(reason)
    }
}
