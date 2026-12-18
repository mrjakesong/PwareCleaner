//
//  Sparkle.swift
//  PwareUpdaterBridge
//
//  Port of PwareCleaner/Logic/AppsUpdater/SparkleUpdateChecker.swift, SparkleUpdateDriver.swift
//  and SparkleUpdateOperation.swift: Sparkle checks the third-party apps' feeds and installs
//  their updates itself (its EdDSA and code signature checks, its installer). The checker gives
//  back what the page shows; the appcast item found is kept here, under a token, so that the
//  installation takes the very update that was shown.
//

import Foundation
import Sparkle

/// An app to check, as the Rust side knows it.
struct SparkleApp: Decodable {
    let path: String
    let name: String
    let version: String
    let build: String?
}

/// What a check found.
struct SparkleFound: Encodable {
    let path: String
    let token: String
    let version: String
    let build: String
    let title: String?
    let description: String?
    let notesLink: String?
    let date: String?
    let isPreRelease: Bool
}

enum SparkleBridge {
    /// The appcast items found by the checks, by token.
    nonisolated(unsafe) private static var items: [String: SUAppcastItem] = [:]
    private static let lock = NSLock()

    static func remember(_ item: SUAppcastItem) -> String {
        let token = UUID().uuidString
        lock.lock()
        items[token] = item
        lock.unlock()
        return token
    }

    static func item(_ token: String) -> SUAppcastItem? {
        lock.lock()
        defer { lock.unlock() }
        return items[token]
    }

    static let currentMacOSVersion: Version = {
        let os = ProcessInfo.processInfo.operatingSystemVersion
        return Version(versionNumber: "\(os.majorVersion).\(os.minorVersion).\(os.patchVersion)", buildNumber: nil)
    }()

    /// The channels allowed when pre-releases are wanted.
    static func channels(_ includePreReleases: Bool) -> Set<String> {
        includePreReleases ? ["beta", "alpha", "nightly", "rc", "dev"] : []
    }

    /// `feedURL(from:)`: SUFeedURL (quotes taken away), else DevMate's address.
    static func feedURL(from bundle: Bundle) -> URL? {
        guard let information = bundle.infoDictionary else { return nil }
        if let text = information["SUFeedURL"] as? String,
           let url = URL(string: text.trimmingCharacters(in: CharacterSet(charactersIn: "'\""))) {
            return url
        }
        guard let identifier = bundle.bundleIdentifier else { return nil }
        let frameworks = try? FileManager.default.contentsOfDirectory(atPath: bundle.bundleURL.appendingPathComponent("Contents/Frameworks").path)
        guard frameworks?.contains(where: { $0.contains("DevMateKit") }) ?? false else { return nil }
        return URL(string: "https://updates.devmate.com")?.appendingPathComponent(identifier).appendingPathExtension("xml")
    }

    /// `checkForUpdates`: the apps checked in batches, each by its own SPUUpdater (on the main
    /// thread, as Sparkle requires). Blocks the calling thread, which must not be the main one.
    static func check(apps: [SparkleApp], includePreReleases: Bool) -> [SparkleFound] {
        var found: [SparkleFound] = []
        let resultLock = NSLock()
        for batch in createOptimalChunks(from: apps, minChunkSize: 5, maxChunkSize: 50) {
            let group = DispatchGroup()
            for app in batch {
                flushBundleCache(path: app.path)
                guard let bundle = Bundle(path: app.path), let feed = feedURL(from: bundle) else { continue }
                group.enter()
                DispatchQueue.main.async {
                    let operation = SparkleCheckerOperation(app: app, bundle: bundle, feedURL: feed, includePreReleases: includePreReleases) { result in
                        if let result {
                            resultLock.lock()
                            found.append(result)
                            resultLock.unlock()
                        }
                        group.leave()
                    }
                    operation.start()
                }
            }
            // A feed that never answers must not hold the page forever.
            _ = group.wait(timeout: .now() + 120)
        }
        resultLock.lock()
        defer { resultLock.unlock() }
        return found
    }
}

/// One SPUUpdater checking one app (`SparkleCheckerOperation`).
private final class SparkleCheckerOperation: NSObject, SPUUserDriver, SPUUpdaterDelegate {
    private let app: SparkleApp
    private let bundle: Bundle
    private let feedURL: URL
    private let includePreReleases: Bool
    private var completion: ((SparkleFound?) -> Void)?
    private var updater: SPUUpdater?
    private var hasCachedResult = false
    private var cachedBestUpdate: SUAppcastItem?
    /// Kept alive until Sparkle is done with it.
    nonisolated(unsafe) private static var running: Set<SparkleCheckerOperation> = []

    init(app: SparkleApp, bundle: Bundle, feedURL: URL, includePreReleases: Bool, completion: @escaping (SparkleFound?) -> Void) {
        self.app = app
        self.bundle = bundle
        self.feedURL = feedURL
        self.includePreReleases = includePreReleases
        self.completion = completion
        super.init()
    }

    func start() {
        Self.running.insert(self)
        let updater = SPUUpdater(hostBundle: bundle, applicationBundle: bundle, userDriver: self, delegate: self)
        do {
            try updater.start()
            self.updater = updater
            updater.checkForUpdates()
        } catch {
            Bridge.log("[sparkle] \(app.name): the updater could not start: \(error.localizedDescription)")
            finish(nil)
        }
    }

    private func finish(_ found: SparkleFound?) {
        completion?(found)
        completion = nil
        updater = nil
        Self.running.remove(self)
    }

    private func result(from item: SUAppcastItem) -> SparkleFound? {
        var isPreRelease = false
        if let channel = item.channel, channel.lowercased() != "release" {
            guard includePreReleases else { return nil }
            isPreRelease = true
        }
        if isPreReleaseVersion(item.displayVersionString) {
            guard includePreReleases else { return nil }
            isPreRelease = true
        }
        let notes = item.releaseNotesURL ?? item.fullReleaseNotesURL
        return SparkleFound(
            path: app.path,
            token: SparkleBridge.remember(item),
            version: item.displayVersionString,
            build: item.versionString,
            title: item.title,
            description: item.itemDescription,
            notesLink: notes?.absoluteString,
            date: item.dateString,
            isPreRelease: isPreRelease)
    }

    // MARK: SPUUserDriver

    func show(_ request: SPUUpdatePermissionRequest, reply: @escaping (SUUpdatePermissionResponse) -> Void) {
        reply(SUUpdatePermissionResponse(automaticUpdateChecks: false, sendSystemProfile: false))
    }

    func showUpdateFound(with appcastItem: SUAppcastItem, state: SPUUserUpdateState, reply: @escaping (SPUUserUpdateChoice) -> Void) {
        Bridge.log("[sparkle] \(app.name): \(appcastItem.displayVersionString) (\(appcastItem.versionString)) found")
        let found = result(from: appcastItem)
        // The check only looks: the update is dismissed here, installed later.
        reply(.dismiss)
        finish(found)
    }

    func showUpdateNotFoundWithError(_ error: Error, acknowledgement: @escaping () -> Void) {
        acknowledgement()
        finish(nil)
    }

    func showUpdaterError(_ error: Error, acknowledgement: @escaping () -> Void) {
        Bridge.log("[sparkle] \(app.name): \(error.localizedDescription)")
        acknowledgement()
        finish(nil)
    }

    func showUpdateInstalledAndRelaunched(_ relaunched: Bool, acknowledgement: @escaping () -> Void) {
        acknowledgement()
        finish(nil)
    }

    func showUserInitiatedUpdateCheck(cancellation: @escaping () -> Void) {}
    func showUpdateReleaseNotes(with downloadData: SPUDownloadData) {}
    func showUpdateReleaseNotesFailedToDownloadWithError(_ error: Error) {}
    func showUpdateInFocus() {}
    func showDownloadInitiated(cancellation: @escaping () -> Void) {}
    func showDownloadDidReceiveExpectedContentLength(_ expectedContentLength: UInt64) {}
    func showDownloadDidReceiveData(ofLength length: UInt64) {}
    func showDownloadDidStartExtractingUpdate() {}
    func showExtractionReceivedProgress(_ progress: Double) {}
    func showReady(toInstallAndRelaunch reply: @escaping (SPUUserUpdateChoice) -> Void) {}
    func showInstallingUpdate(withApplicationTerminated applicationTerminated: Bool, retryTerminatingApplication: @escaping () -> Void) {}
    func showCanCheck(forUpdates canCheckForUpdates: Bool) {}
    func dismissUserInitiatedUpdateCheck() {}
    func showSendingTerminationSignal() {}
    func dismissUpdateInstallation() {}

    // MARK: SPUUpdaterDelegate

    func feedURLString(for updater: SPUUpdater) -> String? {
        feedURL.absoluteString
    }

    func allowedChannels(for updater: SPUUpdater) -> Set<String> {
        SparkleBridge.channels(includePreReleases)
    }

    /// The newest item this Mac can run (pre-releases as chosen), when it is newer than the
    /// installed app by its version or its build (Sparkle asks up to three times).
    func bestValidUpdate(in appcast: SUAppcast, for updater: SPUUpdater) -> SUAppcastItem? {
        if hasCachedResult { return cachedBestUpdate }
        hasCachedResult = true
        let sorted = appcast.items.sorted {
            Version(versionNumber: $0.displayVersionString, buildNumber: nil) > Version(versionNumber: $1.displayVersionString, buildNumber: nil)
        }
        for item in sorted {
            if let minimum = item.minimumSystemVersion,
               SparkleBridge.currentMacOSVersion < Version(versionNumber: minimum, buildNumber: nil) {
                continue
            }
            if let channel = item.channel, channel.lowercased() != "release", !includePreReleases { continue }
            if isPreReleaseVersion(item.displayVersionString), !includePreReleases { continue }
            let displayNewer = Version(versionNumber: item.displayVersionString, buildNumber: nil)
                > Version(versionNumber: app.version, buildNumber: nil)
            let buildNewer = app.build.map { item.versionString.compare($0, options: .numeric) == .orderedDescending } ?? false
            cachedBestUpdate = (displayNewer || buildNewer) ? item : nil
            return cachedBestUpdate
        }
        cachedBestUpdate = nil
        return nil
    }
}

/// The installation of one update (`SparkleUpdateDriver`): Sparkle downloads, checks and
/// installs the item found by the check, without any window.
final class SparkleInstaller: NSObject, SPUUserDriver, SPUUpdaterDelegate {
    private let bundle: Bundle
    private let item: SUAppcastItem
    private let includePreReleases: Bool
    private let progress: (Double, String) -> Void
    private var completion: ((String?) -> Void)?
    private var updater: SPUUpdater?
    private var downloaded: UInt64 = 0
    private var total: UInt64 = 0
    nonisolated(unsafe) private static var running: Set<SparkleInstaller> = []

    init?(path: String, item: SUAppcastItem, includePreReleases: Bool,
          progress: @escaping (Double, String) -> Void, completion: @escaping (String?) -> Void) {
        flushBundleCache(path: path)
        guard let bundle = Bundle(path: path) else { return nil }
        self.bundle = bundle
        self.item = item
        self.includePreReleases = includePreReleases
        self.progress = progress
        self.completion = completion
        super.init()
    }

    /// On the main thread.
    func start() {
        Self.running.insert(self)
        let updater = SPUUpdater(hostBundle: bundle, applicationBundle: bundle, userDriver: self, delegate: self)
        do {
            try updater.start()
            self.updater = updater
            updater.checkForUpdates()
        } catch {
            finish(error.localizedDescription)
        }
    }

    private func finish(_ error: String?) {
        completion?(error)
        completion = nil
        updater = nil
        Self.running.remove(self)
    }

    func show(_ request: SPUUpdatePermissionRequest, reply: @escaping (SUUpdatePermissionResponse) -> Void) {
        reply(SUUpdatePermissionResponse(automaticUpdateChecks: false, sendSystemProfile: false))
    }

    func showUpdateFound(with appcastItem: SUAppcastItem, state: SPUUserUpdateState, reply: @escaping (SPUUserUpdateChoice) -> Void) {
        Bridge.log("Found update: \(appcastItem.displayVersionString), starting download...")
        progress(0, "downloading")
        reply(.install)
    }

    func showDownloadDidReceiveExpectedContentLength(_ expectedContentLength: UInt64) {
        total = expectedContentLength
        Bridge.log("Downloading update (\(ByteCountFormatter.string(fromByteCount: Int64(expectedContentLength), countStyle: .file)))...")
    }

    func showDownloadDidReceiveData(ofLength length: UInt64) {
        downloaded += length
        let fraction = total > 0 ? Double(downloaded) / Double(total) : 0
        progress(min(fraction, 1) * 0.75, "downloading")
    }

    func showExtractionReceivedProgress(_ value: Double) {
        progress(0.75 + value * 0.20, "extracting")
    }

    func showInstallingUpdate(withApplicationTerminated: Bool, retryTerminatingApplication: @escaping () -> Void) {
        Bridge.log(withApplicationTerminated ? "Target app terminated, installing update..." : "Installing update (app will be terminated)...")
        progress(0.95, "installing")
    }

    func showReady(toInstallAndRelaunch reply: @escaping (SPUUserUpdateChoice) -> Void) {
        reply(.install)
    }

    func showUpdateInstalledAndRelaunched(_ relaunched: Bool, acknowledgement: @escaping () -> Void) {
        Bridge.log("Sparkle update installed successfully" + (relaunched ? ", app relaunched" : ""))
        progress(1, "completed")
        acknowledgement()
        finish(nil)
    }

    func showUpdaterError(_ error: Error, acknowledgement: @escaping () -> Void) {
        Bridge.log("Sparkle updater error: \(error.localizedDescription)")
        acknowledgement()
        finish(error.localizedDescription)
    }

    func showUpdateNotFoundWithError(_ error: Error, acknowledgement: @escaping () -> Void) {
        Bridge.log("No update available: \(error.localizedDescription)")
        acknowledgement()
        finish(error.localizedDescription)
    }

    func showUserInitiatedUpdateCheck(cancellation: @escaping () -> Void) {}
    func dismissUserInitiatedUpdateCheck() {}
    func showUpdateReleaseNotes(with downloadData: SPUDownloadData) {}
    func showUpdateReleaseNotesFailedToDownloadWithError(_ error: Error) {}
    func showUpdateInFocus() {}
    func showDownloadInitiated(cancellation: @escaping () -> Void) {}
    func showDownloadDidStartExtractingUpdate() {}
    func showSendingTerminationSignal() {}
    func dismissUpdateInstallation() {}
    func showCanCheck(forUpdates canCheckForUpdates: Bool) {}

    func feedURLString(for updater: SPUUpdater) -> String? {
        SparkleBridge.feedURL(from: updater.hostBundle)?.absoluteString
    }

    func allowedChannels(for updater: SPUUpdater) -> Set<String> {
        SparkleBridge.channels(includePreReleases)
    }

    /// The item of the check, never another one.
    func bestValidUpdate(in appcast: SUAppcast, for updater: SPUUpdater) -> SUAppcastItem? {
        item
    }
}
