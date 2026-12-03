import Foundation
import ServiceManagement

/// Launch at login, registered with the OS (needs the app to run from its .app bundle).
enum LoginItem {
    /// Waiting for the user's approval in System Settings counts as on, so turning the toggle off unregisters it.
    static var isEnabled: Bool { [.enabled, .requiresApproval].contains(SMAppService.mainApp.status) }

    static func set(_ enabled: Bool) throws {
        if enabled {
            try SMAppService.mainApp.register()
        } else {
            try SMAppService.mainApp.unregister()
        }
    }
}
