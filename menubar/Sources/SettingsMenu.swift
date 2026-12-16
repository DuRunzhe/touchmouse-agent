import AppKit
import SwiftUI

/// Invisible anchor used to place the native settings NSMenu under the button.
struct MenuAnchorView: NSViewRepresentable {
    var onReady: (NSView) -> Void

    func makeNSView(context: Context) -> NSView {
        let view = FlippedAnchorView()
        DispatchQueue.main.async { onReady(view) }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}

final class FlippedAnchorView: NSView {
    override var isFlipped: Bool { true }
}

/// Native AppKit menu for the Settings button. Unlike a SwiftUI `Menu`, its
/// items use `NSMenuItem.image`, so the SF Symbols actually show up in the
/// menu on macOS.
@MainActor
final class SettingsMenuController: NSObject {
    private let l10n: L10n
    private let startup: StartupManager

    init(l10n: L10n, startup: StartupManager) {
        self.l10n = l10n
        self.startup = startup
    }

    private static func symbol(_ name: String) -> NSImage? {
        let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)
        image?.isTemplate = true
        return image
    }

    /// macOS 27 hides menu-item images by default; opt in explicitly.
    /// The property only exists in the macOS 27 SDK, while the Intel release
    /// runner can still carry an older SDK — set it through KVC when the
    /// setter is present at runtime.
    private static func showImage(_ item: NSMenuItem) {
        let selector = NSSelectorFromString("setPreferredImageVisibility:")
        guard item.responds(to: selector) else { return }
        item.setValue(NSNumber(value: 1), forKey: "preferredImageVisibility")
    }

    private func makeMenu() -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false

        let languageRoot = NSMenuItem(
            title: l10n.t("language"),
            action: nil,
            keyEquivalent: ""
        )
        languageRoot.image = Self.symbol("globe")
        Self.showImage(languageRoot)
        let languageMenu = NSMenu()
        for code in AppStrings.languageCodes {
            let title: String
            if code == "auto" {
                title = "\(l10n.t("followSystem")) (\(AppStrings.nativeName(AppStrings.resolve("auto"))))"
            } else {
                title = AppStrings.nativeName(code)
            }
            let item = NSMenuItem(
                title: title,
                action: #selector(selectLanguage(_:)),
                keyEquivalent: ""
            )
            item.target = self
            item.representedObject = code
            item.state = l10n.selection == code ? .on : .off
            languageMenu.addItem(item)
        }
        languageRoot.submenu = languageMenu

        let startupItem = NSMenuItem(
            title: l10n.t("startup"),
            action: #selector(toggleStartup(_:)),
            keyEquivalent: ""
        )
        startupItem.target = self
        startupItem.image = Self.symbol("power")
        Self.showImage(startupItem)
        startupItem.state = startup.enabled ? .on : .off

        let loginItem = NSMenuItem(
            title: l10n.t("openLoginItems"),
            action: #selector(openLoginItems(_:)),
            keyEquivalent: ""
        )
        loginItem.target = self
        loginItem.image = Self.symbol("gearshape.2")
        Self.showImage(loginItem)

        menu.addItem(languageRoot)
        menu.addItem(.separator())
        menu.addItem(startupItem)
        menu.addItem(loginItem)
        return menu
    }

    /// Pop the native menu below the Settings button. This blocks until the
    /// menu closes, so the controller stays alive for all item actions.
    func present(from anchorView: NSView?) {
        guard let view = anchorView, view.window != nil else { return }
        let menu = makeMenu()
        menu.popUp(
            positioning: nil,
            at: NSPoint(x: 0, y: view.bounds.height + 4),
            in: view
        )
    }

    @objc private func selectLanguage(_ sender: NSMenuItem) {
        guard let code = sender.representedObject as? String else { return }
        l10n.selection = code
    }

    @objc private func toggleStartup(_ sender: NSMenuItem) {
        startup.setEnabled(!startup.enabled)
    }

    @objc private func openLoginItems(_ sender: NSMenuItem) {
        startup.openLoginItems()
    }
}
