import AppKit
import Foundation

/// Launch-at-login via a per-user LaunchAgent (same approach as AgentIndicator).
final class StartupManager: ObservableObject {
    @Published var enabled: Bool
    @Published var message: String?

    private let label = "com.touchmouse.menubar"

    private var plistURL: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/LaunchAgents/\(label).plist")
    }

    init() {
        let url = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/LaunchAgents/\(label).plist")
        enabled = FileManager.default.fileExists(atPath: url.path)
    }

    func setEnabled(_ on: Bool) {
        if on {
            if install() {
                message = L10n.shared.t("startupEnabled")
            } else {
                message = L10n.shared.t("startupFailed")
            }
        } else {
            uninstall()
            message = L10n.shared.t("startupDisabled")
        }
        enabled = FileManager.default.fileExists(atPath: plistURL.path)
    }

    private func install() -> Bool {
        guard let exe = Bundle.main.executablePath else { return false }
        let plist: [String: Any] = [
            "Label": label,
            "ProgramArguments": [exe],
            "RunAtLoad": true,
            "LimitLoadToSessionType": "Aqua",
        ]
        do {
            try FileManager.default.createDirectory(
                at: plistURL.deletingLastPathComponent(),
                withIntermediateDirectories: true
            )
            let data = try PropertyListSerialization.data(
                fromPropertyList: plist, format: .xml, options: 0
            )
            try data.write(to: plistURL)
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/bin/launchctl")
            process.arguments = ["bootstrap", "gui/\(getuid())", plistURL.path]
            try? process.run()
            process.waitUntilExit()
            return FileManager.default.fileExists(atPath: plistURL.path)
        } catch {
            return false
        }
    }

    private func uninstall() {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/launchctl")
        process.arguments = ["bootout", "gui/\(getuid())", plistURL.path]
        try? process.run()
        process.waitUntilExit()
        try? FileManager.default.removeItem(at: plistURL)
    }

    func openLoginItems() {
        if let url = URL(
            string: "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"
        ) {
            NSWorkspace.shared.open(url)
        }
    }
}
