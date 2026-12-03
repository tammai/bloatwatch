import Foundation
import UserNotifications

/// Alert notifications with a Restart button. Inactive outside an .app bundle (`swift run`), where the
/// notification center has no app identity and raises an exception.
final class Notifier: NSObject, AlertNotifier, UNUserNotificationCenterDelegate {
    private static let category = "ALERT"
    private static let restartAction = "RESTART"
    private static let appKey = "app"

    var onRestart: ((String) -> Void)?
    private let center: UNUserNotificationCenter?

    override init() {
        center = Bundle.main.bundleIdentifier == nil ? nil : UNUserNotificationCenter.current()
        super.init()
        guard let center else { return }
        center.delegate = self
        let restart = UNNotificationAction(identifier: Self.restartAction, title: L10n.text(.actionRestart), options: [])
        center.setNotificationCategories([
            UNNotificationCategory(identifier: Self.category, actions: [restart], intentIdentifiers: []),
        ])
        center.requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    func postAlert(for app: AppSnapshot) {
        guard let center else { return }
        let content = UNMutableNotificationContent()
        content.title = L10n.text(.notifyTitle, app.name)
        content.body = L10n.text(.notifyBody, formatMemory(app.memBytes), formatMemory(app.alertMB * 1024 * 1024))
        content.categoryIdentifier = Self.category
        content.userInfo = [Self.appKey: app.name]
        content.sound = .default
        center.add(UNNotificationRequest(identifier: "alert-\(app.name)", content: content, trigger: nil))
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                withCompletionHandler completionHandler: @escaping () -> Void) {
        if response.actionIdentifier == Self.restartAction,
           let app = response.notification.request.content.userInfo[Self.appKey] as? String {
            DispatchQueue.main.async { self.onRestart?(app) }
        }
        completionHandler()
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner, .sound])
    }
}
