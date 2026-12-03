import Foundation

// Mirrors the lines `bloatwatch --serve` writes and reads (core/src/serve.rs).

enum Level: String, Codable, Comparable {
    case ok, warn, alert

    private var rank: Int { [.ok: 0, .warn: 1, .alert: 2][self]! }
    static func < (a: Level, b: Level) -> Bool { a.rank < b.rank }
}

struct AppSnapshot: Codable, Equatable, Identifiable {
    var name: String
    var running: Bool
    var memBytes: UInt64
    var cpuPct: Double
    var processes: Int
    var level: Level
    var warnMB: UInt64
    var alertMB: UInt64

    var id: String { name }

    /// RAM as a share of the alert threshold, for the row's bar.
    var barFraction: Double {
        guard alertMB > 0 else { return 0 }
        return min(1, Double(memBytes) / Double(alertMB * 1024 * 1024))
    }

    enum CodingKeys: String, CodingKey {
        case name, running, processes, level
        case memBytes = "mem_bytes", cpuPct = "cpu_pct", warnMB = "warn_mb", alertMB = "alert_mb"
    }
}

struct CoreConfig: Codable, Equatable {
    var intervalSecs: UInt64
    var warnMB: UInt64
    var alertMB: UInt64
    var apps: [AppConfig]

    enum CodingKeys: String, CodingKey {
        case apps
        case intervalSecs = "interval_secs", warnMB = "warn_mb", alertMB = "alert_mb"
    }
}

struct AppConfig: Codable, Equatable, Identifiable {
    /// Local only, so a row keeps its selection while its name is edited.
    var id = UUID()
    var name: String
    var patterns: [String]
    var warnMB: UInt64?
    var alertMB: UInt64?
    var launchMacos: String?
    var launchWindows: String?
    var launchLinux: String?

    enum CodingKeys: String, CodingKey {
        case name
        case patterns = "match", warnMB = "warn_mb", alertMB = "alert_mb"
        case launchMacos = "launch_macos", launchWindows = "launch_windows", launchLinux = "launch_linux"
    }

    static func == (a: AppConfig, b: AppConfig) -> Bool {
        a.name == b.name && a.patterns == b.patterns && a.warnMB == b.warnMB && a.alertMB == b.alertMB
            && a.launchMacos == b.launchMacos && a.launchWindows == b.launchWindows && a.launchLinux == b.launchLinux
    }
}

/// Any line from the core; which fields are set depends on `type`.
struct Inbound: Decodable {
    var type: String
    var id: Int?
    var ok: Bool?
    var error: String?
    var apps: [AppSnapshot]?
    var heaviest: Int?
    var config: CoreConfig?
    var processes: [String]?
    var configError: String?
    var backup: String?

    enum CodingKeys: String, CodingKey {
        case type, id, ok, error, apps, heaviest, config, processes, backup
        case configError = "config_error"
    }
}

struct Reply {
    var ok: Bool
    var error: String?
    var config: CoreConfig?
    var processes: [String]?
    /// Set by get_config while config.toml can't be read and the defaults stand in for it.
    var configError: String?
    /// Where save_config kept the broken config.toml before replacing it.
    var backup: String?
}

func formatMemory(_ bytes: UInt64) -> String {
    let mb = Double(bytes) / 1024 / 1024
    return mb >= 1024 ? String(format: "%.1f GB", mb / 1024) : String(format: "%.0f MB", mb)
}
