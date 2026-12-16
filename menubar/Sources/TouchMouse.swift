import AppKit
import ApplicationServices
import CoreImage
import Darwin
import SwiftUI

// MARK: - 状态模型

struct AgentClient: Decodable {
    let name: String
    let addr: String
    let connectedAt: Int?

    enum CodingKeys: String, CodingKey {
        case name, addr
        case connectedAt = "connected_at"
    }
}

/// Agent 写进 `status.json` 的授权快照（见 docs/onboarding.md）。
struct AgentPermissions: Decodable {
    let platform: String?
    let accessibility: Bool?
    let automation: Bool?
    let uinput: Bool?
    let systemGestures: Bool?

    enum CodingKeys: String, CodingKey {
        case platform, accessibility, automation, uinput
        case systemGestures = "system_gestures"
    }
}

struct AgentStatus: Decodable {
    let ip: String
    let port: Int
    let token: String
    let name: String
    let pid: Int32
    let client: AgentClient?
    let permissions: AgentPermissions?
}

/// 三态引导：A 未授权辅助功能、B 已授权辅助功能但未授权自动化、C 全部授权。
enum OnboardingState: Equatable {
    case accessibility
    case automation
    case ready
}

// MARK: - 控制器

@MainActor
final class AgentController: ObservableObject {
    @Published var status: AgentStatus?
    @Published var running = false
    @Published var trusted = false
    @Published var errorKey: String?
    @Published var errorDetail: String?

    private var process: Process?
    private var timer: Timer?
    private var watchSource: DispatchSourceFileSystemObject?
    private var lastClientKey: String?
    private var lastGateKey: String?

    private var statusURL: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".touchmouse/status.json")
    }

    private var logURL: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".touchmouse/agent.log")
    }

    init() {
        refresh()
        startIfNeeded()
        startWatching()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }
        NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in self?.terminateChild() }
        }
    }

    // MARK: 状态

    func refresh() {
        trusted = AXIsProcessTrusted()

        if let data = try? Data(contentsOf: statusURL),
           let decoded = try? JSONDecoder().decode(AgentStatus.self, from: data),
           isAlive(decoded.pid) {
            status = decoded
            running = true
            errorKey = nil
            errorDetail = nil
            noteTransition(decoded.client.map { "\($0.name)@\($0.addr)" })
            noteGate()
            return
        }

        status = nil
        running = process?.isRunning ?? false
        noteTransition(nil)
        noteGate()
    }

    /// 当前应展示的引导状态。
    var gateState: OnboardingState {
        guard trusted else { return .accessibility }
        return permissions?.automation == true ? .ready : .automation
    }

    /// 辅助功能已授权时，自动化探测是否还没出结果。
    var automationPending: Bool {
        trusted && (permissions?.automation == nil)
    }

    var permissions: AgentPermissions? {
        status?.permissions
    }

    private func isAlive(_ pid: Int32) -> Bool {
        kill(pid, 0) == 0
    }

    /// 监听 ~/.touchmouse 目录变化：Agent 一写 status.json 就立刻刷新，
    /// 不依赖轮询间隔。
    private func startWatching() {
        let dir = statusURL.deletingLastPathComponent()
        try? FileManager.default.createDirectory(
            at: dir,
            withIntermediateDirectories: true
        )
        let fd = open(dir.path, O_EVTONLY)
        guard fd >= 0 else { return }
        let source = DispatchSource.makeFileSystemObjectSource(
            fileDescriptor: fd,
            eventMask: [.write, .rename, .delete, .extend, .attrib],
            queue: .main
        )
        source.setEventHandler { [weak self] in
            Task { @MainActor in self?.refresh() }
        }
        source.setCancelHandler { close(fd) }
        source.resume()
        watchSource = source
    }

    private func noteTransition(_ key: String?) {
        guard key != lastClientKey else { return }
        lastClientKey = key
        let text = key.map { "connected \($0)" } ?? "disconnected"
        writeMenuBarLog(text)
    }

    /// 引导状态变化也记一行，方便复盘（授权 → 自动进入下一态）。
    private func noteGate() {
        let gate = gateState
        let key: String
        switch gate {
        case .accessibility: key = "gate=accessibility"
        case .automation: key = "gate=automation"
        case .ready: key = "gate=ready"
        }
        guard key != lastGateKey else { return }
        lastGateKey = key
        writeMenuBarLog(key)
    }

    private func writeMenuBarLog(_ text: String) {
        let url = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".touchmouse/menubar.log")
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let stamp = formatter.string(from: Date())
        let line = "\(stamp) \(text)\n"
        if let handle = try? FileHandle(forWritingTo: url) {
            handle.seekToEndOfFile()
            handle.write(line.data(using: .utf8)!)
            try? handle.close()
        } else {
            try? line.write(to: url, atomically: true, encoding: .utf8)
        }
    }

    // MARK: 生命周期

    func startIfNeeded() {
        refresh()
        if running { return }

        guard let exe = Bundle.main.url(forResource: "tm-agent", withExtension: nil) else {
            errorKey = "errorAgentMissing"
            return
        }

        try? FileManager.default.createDirectory(
            at: logURL.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )

        let child = Process()
        child.executableURL = exe
        child.arguments = ["--no-qr", "--no-prompt"]
        if let handle = try? FileHandle(forWritingTo: logURL) {
            handle.seekToEndOfFile()
            child.standardOutput = handle
            child.standardError = handle
        }
        child.terminationHandler = { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }

        do {
            try child.run()
            process = child
            errorKey = nil
            errorDetail = nil
        } catch {
            errorKey = "errorStartFailed"
            errorDetail = error.localizedDescription
        }

        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 900_000_000)
            self.refresh()
        }
    }

    func restart() {
        terminateChild()
        if let pid = status?.pid { kill(pid, SIGTERM) }
        status = nil
        running = false
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 700_000_000)
            self.startIfNeeded()
        }
    }

    func stop() {
        terminateChild()
        if let pid = status?.pid { kill(pid, SIGTERM) }
        status = nil
        running = false
    }

    private func terminateChild() {
        process?.terminate()
        process = nil
    }

    // MARK: 外部动作

    func openAccessibility() {
        let url = URL(
            string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        )!
        NSWorkspace.shared.open(url)
    }

    /// 「开启增强手势」：跳到「隐私与安全性 → 自动化」。
    func openAutomation() {
        let url = URL(
            string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation"
        )!
        NSWorkspace.shared.open(url)
    }

    func openLog() {
        try? FileManager.default.createDirectory(
            at: logURL.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        if !FileManager.default.fileExists(atPath: logURL.path) {
            FileManager.default.createFile(atPath: logURL.path, contents: nil)
        }
        NSWorkspace.shared.open(logURL)
    }

    func quit() {
        terminateChild()
        if let pid = status?.pid { kill(pid, SIGTERM) }
        NSApplication.shared.terminate(nil)
    }
}

// MARK: - 二维码

enum QRCode {
    static func makeImage(_ text: String, size: CGFloat) -> NSImage? {
        let filter = CIFilter(name: "CIQRCodeGenerator")
        guard let filter else { return nil }
        filter.setValue(text.data(using: .utf8), forKey: "inputMessage")
        filter.setValue("M", forKey: "inputCorrectionLevel")
        guard let output = filter.outputImage else { return nil }

        let scale = size / output.extent.width
        let scaled = output.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
        guard let cg = CIContext().createCGImage(scaled, from: scaled.extent) else {
            return nil
        }
        return NSImage(cgImage: cg, size: NSSize(width: size, height: size))
    }
}

// MARK: - 视图

struct MenuView: View {
    @ObservedObject var controller: AgentController
    @ObservedObject private var l10n = L10n.shared
    @Environment(\.openWindow) private var openWindow
    @EnvironmentObject private var updater: Updater
    @StateObject private var startup = StartupManager()
    @State private var settingsAnchor: NSView?

    private var gate: OnboardingState { controller.gateState }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            header

            if gate == .accessibility {
                accessibilityGuide
            } else {
                pairingSection
                capabilities
            }

            Divider()

            HStack {
                Button(controller.running ? l10n.t("restart") : l10n.t("start")) {
                    controller.running ? controller.restart() : controller.startIfNeeded()
                }
                Button(l10n.t("logs")) { controller.openLog() }
                Spacer()
                Button(l10n.t("quit")) { controller.quit() }
            }
            .controlSize(.small)

            HStack {
                Button {
                    let menu = SettingsMenuController(l10n: l10n, startup: startup)
                    menu.present(from: settingsAnchor)
                } label: {
                    HStack(spacing: 4) {
                        Label(l10n.t("settings"), systemImage: "gearshape")
                        Image(systemName: "chevron.down")
                            .font(.caption2)
                            .accessibilityHidden(true)
                    }
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(l10n.t("settings")))
                .background(MenuAnchorView { view in settingsAnchor = view })
                Spacer()
                Button {
                    openAbout()
                } label: {
                    Label(l10n.t("about"), systemImage: "info.circle")
                }
                .accessibilityLabel(Text(l10n.t("about")))
            }
            .controlSize(.small)
        }
        .padding(12)
        .frame(width: 300)
    }


    private func openAbout() {
        switch updater.state {
        case .downloading, .verifying, .extracting, .installing, .done:
            // An install is in flight: bring its progress window forward.
            openWindow(id: "update")
        default:
            updater.check()
            openWindow(id: "about")
        }
        NSApp.activate(ignoringOtherApps: true)
    }

    // MARK: 头部 / 状态

    private var header: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(stateColor)
                .frame(width: 8, height: 8)
                .accessibilityHidden(true)
            Text(stateText)
                .font(.headline)
            Spacer()
            Text("TouchMouse")
                .font(.caption2)
                .foregroundStyle(.secondary)
        }
    }

    private var isConnected: Bool {
        controller.status?.client != nil
    }

    private var stateText: String {
        if gate == .accessibility { return l10n.t("needsPermission") }
        if !controller.running { return l10n.t("stopped") }
        return isConnected ? l10n.t("connected") : l10n.t("waiting")
    }

    private var stateColor: Color {
        if gate == .accessibility { return .orange }
        if !controller.running { return .red }
        return isConnected ? .green : .orange
    }

    // MARK: 状态 A：辅助功能引导

    private var accessibilityGuide: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(l10n.t("accessibilityGuide"))
                .font(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)

            OnboardingStep(
                number: 1,
                icon: "gearshape",
                title: l10n.t("step1Title"),
                detail: l10n.t("step1Detail")
            )
            OnboardingStep(
                number: 2,
                icon: "checkmark.circle",
                title: l10n.t("step2Title"),
                detail: l10n.t("step2Detail")
            )
            OnboardingStep(
                number: 3,
                icon: "bolt.fill",
                title: l10n.t("step3Title"),
                detail: l10n.t("step3Detail")
            )

            Button {
                controller.openAccessibility()
            } label: {
                Label(l10n.t("openSettings"), systemImage: "gearshape")
                    .frame(maxWidth: .infinity)
            }
            .accessibilityLabel(Text(l10n.t("openSettings")))
            .buttonStyle(.borderedProminent)
            .tint(.orange)

            Text(l10n.t("recompileNote"))
                .font(.caption2)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: 配对信息

    @ViewBuilder
    private var pairingSection: some View {
        if let status = controller.status {
            pairing(status)
        } else if let errorKey = controller.errorKey {
            Text(l10n.t(errorKey) + (controller.errorDetail.map { ": \($0)" } ?? ""))
                .font(.caption)
                .foregroundStyle(.red)
        } else {
            Text(l10n.t("starting"))
                .font(.caption)
                .foregroundStyle(.secondary)
        }
    }

    private func pairing(_ status: AgentStatus) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: isConnected ? "iphone.gen3" : "iphone.slash")
                    .foregroundStyle(isConnected ? Color.green : Color.secondary)
                    .accessibilityHidden(true)
                if let client = status.client {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(client.name)
                            .font(.caption)
                            .lineLimit(1)
                            .truncationMode(.middle)
                        HStack(spacing: 4) {
                            Text(client.addr)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(.secondary)
                            if let since = client.connectedAt {
                                Text("· \(durationText(since: since))")
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                } else {
                    Text(l10n.t("phoneNotConnected"))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }
            Text(verbatim: "\(status.ip):\(status.port)")
                .font(.system(.caption, design: .monospaced))
                .foregroundStyle(.secondary)

            HStack(spacing: 10) {
                if let image = QRCode.makeImage(pairingURI(status), size: 116) {
                    Image(nsImage: image)
                        .interpolation(.none)
                        .background(Color.white)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                        .accessibilityLabel(Text(l10n.t("qrCodeLabel")))
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(l10n.t("pairingCode"))
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Text(status.token)
                        .font(.system(.title3, design: .monospaced))
                        .textSelection(.enabled)
                    Text(status.name)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }
                Spacer(minLength: 0)
            }

            Text(l10n.t("pairingHint"))
                .font(.caption2)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func durationText(since: Int) -> String {
        let elapsed = max(0, Int(Date().timeIntervalSince1970) - since)
        if elapsed < 60 { return String(format: l10n.t("durSeconds"), elapsed) }
        if elapsed < 3600 {
            return String(format: l10n.t("durMinutes"), elapsed / 60, elapsed % 60)
        }
        return String(format: l10n.t("durHours"), elapsed / 3600, (elapsed % 3600) / 60)
    }

    private func pairingURI(_ status: AgentStatus) -> String {
        let name = status.name.addingPercentEncoding(
            withAllowedCharacters: CharacterSet(charactersIn:
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        ) ?? ""
        return "touchmouse://pair?h=\(status.ip)&p=\(status.port)&t=\(status.token)&n=\(name)&v=1"
    }

    // MARK: 能力表（按授权分组）

    private var capabilities: some View {
        let automation = controller.permissions?.automation == true
        return VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                Text(l10n.t("capabilities"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                Spacer(minLength: 0)
                Text(l10n.t("capAccessibility"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
                    .minimumScaleFactor(0.7)
                    .frame(width: 62)
                Text(l10n.t("capAutomation"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
                    .minimumScaleFactor(0.7)
                    .frame(width: 54)
            }
            Divider()
            CapabilityRow(
                name: l10n.t("capPointer"),
                needsAutomation: false,
                automationGranted: automation
            )
            CapabilityRow(
                name: l10n.t("capKeyboard"),
                needsAutomation: false,
                automationGranted: automation
            )
            CapabilityRow(
                name: l10n.t("capMission"),
                needsAutomation: false,
                automationGranted: automation
            )
            CapabilityRow(
                name: l10n.t("capEnhanced"),
                needsAutomation: true,
                automationGranted: automation
            )

            if automation {
                Text(l10n.t("allEnabled"))
                    .font(.caption2)
                    .foregroundStyle(.primary)
            } else if controller.automationPending {
                Text(l10n.t("detectingAutomation"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            } else {
                Button {
                    controller.openAutomation()
                } label: {
                    Label(l10n.t("enableEnhanced"), systemImage: "wand.and.stars")
                        .frame(maxWidth: .infinity)
                }
                .accessibilityLabel(Text(l10n.t("enableEnhanced")))
                .buttonStyle(.borderedProminent)
                .tint(.blue)
                .controlSize(.small)

                Text(l10n.t("automationHint"))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// 三步引导里的一行：序号 + 图标 + 标题 + 说明。
struct OnboardingStep: View {
    let number: Int
    let icon: String
    let title: String
    let detail: String

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            ZStack {
                Circle()
                    .fill(Color.orange.opacity(0.18))
                    .frame(width: 22, height: 22)
                Text("\(number)")
                    .font(.caption2.bold())
                    .foregroundStyle(.orange)
            }
            VStack(alignment: .leading, spacing: 1) {
                Label(title, systemImage: icon)
                    .font(.caption)
                    .fontWeight(.medium)
                Text(detail)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(number). \(title). \(detail)"))
    }
}

/// 能力表的一行：辅助功能列恒为可用（状态 B/C 才展示），自动化列按授权点亮。
struct CapabilityRow: View {
    let name: String
    let needsAutomation: Bool
    let automationGranted: Bool

    @ObservedObject private var l10n = L10n.shared

    private var available: Bool {
        !needsAutomation || automationGranted
    }

    private var statusText: String {
        var parts = ["\(l10n.t("capAccessibility")): \(l10n.t("capEnabled"))"]
        if needsAutomation {
            let state = automationGranted ? l10n.t("capEnabled") : l10n.t("capDisabled")
            parts.append("\(l10n.t("capAutomation")): \(state)")
        }
        return parts.joined(separator: ", ")
    }

    var body: some View {
        HStack(spacing: 4) {
            Text(name)
                .font(.caption)
                .foregroundStyle(available ? .primary : .secondary)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            Image(systemName: "checkmark.circle.fill")
                .font(.caption2)
                .foregroundStyle(.green)
                .frame(width: 62)
                .accessibilityHidden(true)
            Group {
                if needsAutomation {
                    Image(systemName: automationGranted
                        ? "checkmark.circle.fill" : "minus.circle")
                        .foregroundStyle(automationGranted ? Color.green : Color.secondary)
                } else {
                    Text("—")
                        .foregroundStyle(.secondary)
                }
            }
            .font(.caption2)
            .frame(width: 54)
            .accessibilityHidden(true)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(name))
        .accessibilityValue(Text(statusText))
    }
}

// MARK: - App

@main
struct TouchMouseApp: App {
    @StateObject private var controller = AgentController()
    @StateObject private var updater = Updater()
    @ObservedObject private var l10n = L10n.shared

    var body: some Scene {
        MenuBarExtra {
            MenuView(controller: controller).environmentObject(updater)
        } label: {
            Image(systemName: menuBarIcon)
                .accessibilityLabel(Text("TouchMouse"))
        }
        .menuBarExtraStyle(.window)

        Window(l10n.t("about"), id: "about") {
            AboutView().environmentObject(updater)
        }
        .windowResizability(.contentSize)

        Window(l10n.t("updateTitle"), id: "update") {
            UpdateView().environmentObject(updater)
        }
        .windowResizability(.contentSize)
    }

    private var menuBarIcon: String {
        if !controller.trusted { return "exclamationmark.triangle" }
        return controller.status?.client != nil ? "computermouse.fill" : "computermouse"
    }
}
