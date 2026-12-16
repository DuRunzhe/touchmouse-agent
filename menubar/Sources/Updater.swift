import AppKit
import CryptoKit
import Foundation

enum UpdateError: LocalizedError {
    case notSupported
    case badResponse
    case badRelease
    case checksumMismatch
    case extractFailed
    case installFailed

    var messageKey: String {
        switch self {
        case .notSupported: return "updateUnsupported"
        case .badResponse: return "errorUpdateBadResponse"
        case .badRelease: return "errorUpdateBadRelease"
        case .checksumMismatch: return "errorUpdateChecksum"
        case .extractFailed: return "errorUpdateExtract"
        case .installFailed: return "errorUpdateInstall"
        }
    }

    var errorDescription: String? { L10n.shared.t(messageKey) }
}

@MainActor
final class Updater: ObservableObject {
    enum State: Equatable {
        case idle
        case checking
        case upToDate
        case available(String)
        case downloading
        case verifying
        case extracting
        case installing
        case done
        case failed(String)
        case checkFailed
    }

    @Published var state: State = .idle
    /// Download progress (0...1) while fetching; nil means indeterminate.
    @Published var progress: Double?
    /// Version being installed, shown in the Software Update window title area.
    @Published var targetVersion: String?

    private let repo = "DuRunzhe/touchmouse-agent"

    var currentVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }

    var isBusy: Bool {
        switch state {
        case .checking, .downloading, .verifying, .extracting, .installing: return true
        default: return false
        }
    }

    enum Channel { case stable, alpha }

    /// Ask GitHub for the newest stable release on a background task.
    func check() { startCheck(.stable) }

    /// The quiet "Get the alpha version" link uses the pre-release channel.
    func checkAlpha() { startCheck(.alpha) }

    private func startCheck(_ channel: Channel) {
        guard !isBusy else { return }
        progress = nil
        targetVersion = nil
        state = .checking
        Task { [weak self] in
            guard let self else { return }
            do {
                let latest = try await self.fetchLatestVersion(channel)
                if Self.isNewer(latest, than: self.currentVersion) {
                    self.state = .available(latest)
                } else {
                    self.state = .upToDate
                }
            } catch {
                self.state = .checkFailed
            }
        }
    }

    /// Download the mac app for the release, replace the running bundle and relaunch.
    func install(version: String) {
        guard !isBusy else { return }
        targetVersion = version
        progress = nil
        state = .downloading
        Task { [weak self] in
            guard let self else { return }
            do {
                try await self.performInstall(version: version)
                self.state = .done
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                self.relaunch()
            } catch {
                self.state = .failed(error.localizedDescription)
            }
        }
    }

    private func fetchLatestVersion(_ channel: Channel) async throws -> String {
        let urlString: String
        switch channel {
        case .stable:
            urlString = "https://api.github.com/repos/\(repo)/releases/latest"
        case .alpha:
            urlString = "https://api.github.com/repos/\(repo)/releases?per_page=30"
        }
        guard let url = URL(string: urlString) else { throw UpdateError.badResponse }
        var request = URLRequest(url: url)
        request.setValue("TouchMouse", forHTTPHeaderField: "User-Agent")
        request.timeoutInterval = 15
        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw UpdateError.badResponse
        }

        let tag: String
        switch channel {
        case .stable:
            guard let json = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let value = json["tag_name"] as? String else {
                throw UpdateError.badRelease
            }
            tag = value
        case .alpha:
            guard let list = try JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
                throw UpdateError.badRelease
            }
            let prerelease = list.first {
                ($0["prerelease"] as? Bool) == true && ($0["draft"] as? Bool) != true
            }
            guard let value = prerelease?["tag_name"] as? String else {
                throw UpdateError.badRelease
            }
            tag = value
        }
        return tag.hasPrefix("v") ? String(tag.dropFirst()) : tag
    }

    private static func isNewer(_ candidate: String, than current: String) -> Bool {
        let a = candidate.split(separator: ".").map { Int($0) ?? 0 }
        let b = current.split(separator: ".").map { Int($0) ?? 0 }
        let count = max(a.count, b.count)
        for i in 0..<count {
            let x = i < a.count ? a[i] : 0
            let y = i < b.count ? b[i] : 0
            if x != y { return x > y }
        }
        return false
    }

    private func performInstall(version: String) async throws {
        guard Bundle.main.bundlePath.hasSuffix(".app") else { throw UpdateError.notSupported }
        #if arch(arm64)
        let arch = "aarch64-apple-darwin"
        #else
        let arch = "x86_64-apple-darwin"
        #endif
        let asset = "touchmouse-agent-\(arch).app.tar.gz"
        let base = "https://github.com/\(repo)/releases/download/v\(version)"

        let downloadURL = URL(string: "\(base)/\(asset)")!
        let (bytes, response) = try await URLSession.shared.bytes(from: downloadURL)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw UpdateError.badResponse
        }
        let expected = response.expectedContentLength
        var archive = Data()
        if expected > 0 { archive.reserveCapacity(Int(expected)) }
        var received = 0
        for try await byte in bytes {
            archive.append(byte)
            received += 1
            if expected > 0 && received % 4096 == 0 {
                progress = min(1.0, Double(received) / Double(expected))
            }
        }

        progress = nil
        state = .verifying
        if let shaURL = URL(string: "\(base)/\(asset).sha256"),
           let (shaData, shaResponse) = try? await URLSession.shared.data(from: shaURL),
           let shaHTTP = shaResponse as? HTTPURLResponse,
           (200..<300).contains(shaHTTP.statusCode),
           let expectedHash = String(data: shaData, encoding: .utf8)?
               .trimmingCharacters(in: .whitespacesAndNewlines),
           !expectedHash.isEmpty {
            let digest = SHA256.hash(data: archive)
            let actual = digest.map { String(format: "%02x", $0) }.joined()
            guard actual == expectedHash else { throw UpdateError.checksumMismatch }
        }

        state = .extracting
        let temp = FileManager.default.temporaryDirectory
            .appendingPathComponent("touchmouse-update-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: temp, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: temp) }
        let archiveURL = temp.appendingPathComponent(asset)
        try archive.write(to: archiveURL)
        try run("/usr/bin/tar", ["-xzf", archiveURL.path, "-C", temp.path])
        let newApp = temp.appendingPathComponent("TouchMouse.app")
        guard FileManager.default.fileExists(atPath: newApp.path) else {
            throw UpdateError.extractFailed
        }

        state = .installing
        let current = Bundle.main.bundleURL
        let backup = temp.appendingPathComponent("Previous.app")
        do {
            try FileManager.default.moveItem(at: current, to: backup)
        } catch {
            throw UpdateError.installFailed
        }
        do {
            try FileManager.default.copyItem(at: newApp, to: current)
        } catch {
            try? FileManager.default.moveItem(at: backup, to: current)
            throw UpdateError.installFailed
        }
    }

    private func run(_ launchPath: String, _ arguments: [String]) throws {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: launchPath)
        process.arguments = arguments
        try process.run()
        process.waitUntilExit()
        if process.terminationStatus != 0 {
            throw UpdateError.extractFailed
        }
    }

    private func relaunch() {
        let app = Bundle.main.bundleURL.path
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/sh")
        process.arguments = ["-c", "sleep 1; /usr/bin/open -n \"\(app)\""]
        try? process.run()
        NSApplication.shared.terminate(nil)
    }
}
