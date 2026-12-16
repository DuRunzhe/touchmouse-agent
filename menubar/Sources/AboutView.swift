import AppKit
import SwiftUI

/// About window, mirroring AgentIndicator's layout: icon, name, version,
/// description, update button, project links, copyright, close. Opening the
/// window starts an update check automatically.
struct AboutView: View {
    @EnvironmentObject private var updater: Updater
    @ObservedObject private var l10n = L10n.shared
    @Environment(\.openWindow) private var openWindow

    private let repo = "DuRunzhe/touchmouse-agent"

    var body: some View {
        VStack(spacing: 0) {
            Image(nsImage: NSApplication.shared.applicationIconImage)
                .resizable()
                .interpolation(.high)
                .frame(width: 64, height: 64)
                .accessibilityHidden(true)
                .padding(.top, 24)

            Text("TouchMouse")
                .font(.system(size: 15, weight: .bold))
                .frame(height: 24)
                .padding(.top, 8)

            Text("\(l10n.t("aboutVersion")) \(updater.currentVersion)")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .frame(height: 16)
                .padding(.top, 4)

            Text(l10n.t("aboutDesc"))
                .font(.system(size: 12))
                .multilineTextAlignment(.center)
                .frame(width: 336)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 12)

            updateButton
                .padding(.top, 20)

            Button(l10n.t("aboutAlpha")) { updater.checkAlpha() }
                .buttonStyle(.plain)
                .font(.system(size: 12))
                .foregroundStyle(.blue)
                .disabled(updater.isBusy)
                .padding(.top, 8)

            HStack(spacing: 12) {
                Link(l10n.t("projectHome"), destination: URL(string: "https://github.com/\(repo)")!)
                Link(l10n.t("reportIssue"), destination: URL(string: "https://github.com/\(repo)/issues")!)
                Link(l10n.t("releases"), destination: URL(string: "https://github.com/\(repo)/releases")!)
            }
            .font(.system(size: 12))
            .padding(.top, 16)

            Text(l10n.t("aboutCopyright"))
                .font(.system(size: 10))
                .foregroundStyle(.secondary)
                .padding(.top, 20)

            Button(l10n.t("close")) {
                NSApp.keyWindow?.performClose(nil)
            }
            .keyboardShortcut(.cancelAction)
            .frame(width: 96, height: 28)
            .padding(.top, 20)
        }
        .padding(.bottom, 24)
        .frame(width: 380)
        .onAppear {
            if !updater.isBusy { updater.check() }
        }
    }

    @ViewBuilder
    private var updateButton: some View {
        switch updater.state {
        case .idle:
            updateButtonView(l10n.t("checkUpdates"), enabled: true) { updater.check() }
        case .checking:
            updateButtonView(l10n.t("checking"), enabled: false) {}
        case .upToDate:
            updateButtonView(l10n.t("upToDate"), enabled: false) {}
        case .available(let version):
            updateButtonView(
                String(format: l10n.t("updateAvailable"), version as NSString),
                enabled: true
            ) {
                startUpdate(version)
            }
        case .failed, .checkFailed:
            updateButtonView(l10n.t("checkUpdates"), enabled: true) { updater.check() }
        default:
            updateButtonView(
                String(format: l10n.t("updateAvailable"), (updater.targetVersion ?? "") as NSString),
                enabled: false
            ) {}
        }
    }

    private func updateButtonView(
        _ title: String,
        enabled: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Text(title)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .frame(width: 240, height: 28)
        }
        .buttonStyle(.bordered)
        .disabled(!enabled)
        .keyboardShortcut(.defaultAction)
    }

    private func startUpdate(_ version: String) {
        let aboutWindow = NSApp.keyWindow
        openWindow(id: "update")
        updater.install(version: version)
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
            aboutWindow?.close()
        }
    }
}

/// Progress window shown while an update is downloading/installing.
struct UpdateView: View {
    @EnvironmentObject private var updater: Updater
    @ObservedObject private var l10n = L10n.shared

    var body: some View {
        VStack(spacing: 0) {
            Text(detailText)
                .font(.system(size: 13))
                .padding(.top, 22)

            Group {
                if let value = progressValue {
                    ProgressView(value: value)
                } else {
                    ProgressView()
                }
            }
            .progressViewStyle(.linear)
            .frame(width: 300)
            .accessibilityLabel(Text(statusText.isEmpty ? l10n.t("updateTitle") : statusText))
            .padding(.top, 14)

            Text(statusText)
                .font(.system(size: 11))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(width: 320)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 10)

            if showsCloseButton {
                Button(l10n.t("close")) {
                    NSApp.keyWindow?.performClose(nil)
                }
                .keyboardShortcut(.cancelAction)
                .frame(width: 96, height: 28)
                .padding(.top, 14)
            }
        }
        .frame(width: 380, height: 150, alignment: .top)
    }

    private var detailText: String {
        guard let version = updater.targetVersion else { return l10n.t("updateTitle") }
        return String(format: l10n.t("updateAvailable"), version as NSString)
    }

    private var progressValue: Double? {
        if updater.state == .done { return 1.0 }
        return updater.progress
    }

    private var statusText: String {
        switch updater.state {
        case .downloading:
            if let progress = updater.progress {
                return "\(l10n.t("downloading")) \(Int((progress * 100).rounded()))%"
            }
            return l10n.t("downloading")
        case .verifying:
            return l10n.t("verifying")
        case .extracting:
            return l10n.t("extracting")
        case .installing:
            return l10n.t("installing")
        case .done:
            return l10n.t("updateDone")
        case .failed(let message):
            return "\(l10n.t("updateFailed")): \(message)"
        default:
            return ""
        }
    }

    private var showsCloseButton: Bool {
        if case .failed = updater.state { return true }
        return false
    }
}
