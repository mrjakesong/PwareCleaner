//
//  Shims.swift
//  PwareUpdaterBridge
//
//  What the Swift files copied from the Swift app expect from it (AlinFoundation's printOS,
//  the console, the updater's debug log, privileged commands), reduced to what the bridge
//  needs: the text goes to the Rust side through the log callback, and the root commands
//  through the privileged callback (the administrator prompt of app/src/removal.rs).
//

import Foundation

/// The pages of the Swift app, only for the console's "source".
enum CurrentPage {
    case updater
    var title: String { "Updater" }
}

/// `GlobalConsoleManager`: every line goes to the Rust side (the debug console).
@MainActor
final class GlobalConsoleManager {
    static let shared = GlobalConsoleManager()
    func appendOutput(_ text: String, source: String) {
        Bridge.log(text.hasSuffix("\n") ? String(text.dropLast()) : text)
    }
}

/// The sources of the updater's debug log.
enum UpdateSource {
    case homebrew, appStore, sparkle, unsupported, current
}

/// `UpdaterDebugLogger`: the lines go to the Rust side with their source.
final class UpdaterDebugLogger: @unchecked Sendable {
    static let shared = UpdaterDebugLogger()
    func log(_ source: UpdateSource, _ message: String) {
        Bridge.log("[\(source)] \(message)")
    }
}

/// AlinFoundation's `printOS`.
func printOS(_ items: Any..., separator: String = " ") {
    Bridge.log(items.map { "\($0)" }.joined(separator: separator))
}

/// The path with every symbolic link resolved (the path itself when it does not exist).
func resolvedPath(_ path: String) -> String {
    guard let resolved = realpath(path, nil) else { return path }
    defer { free(resolved) }
    return String(cString: resolved)
}

/// A path inside the user's private temporary folder.
func privateTempPath(_ name: String) -> String {
    (NSTemporaryDirectory() as NSString).appendingPathComponent(name)
}

/// A root shell command behind the administrator prompt, run by the Rust side.
func runSUCommand(
    _ command: String,
    errorContext: String? = nil,
    throwOnFailure: Bool = false
) async throws -> (success: Bool, output: String) {
    let (success, output) = Bridge.privileged(command)
    if !success, let context = errorContext {
        printOS("\(context): \(output)")
    }
    if throwOnFailure && !success {
        throw NSError(domain: "SU Command", code: 1, userInfo: [NSLocalizedDescriptionKey: output])
    }
    return (success, output)
}

/// `createOptimalChunks`.
func createOptimalChunks<T>(from array: [T], minChunkSize: Int = 10, maxChunkSize: Int = 50) -> [[T]] {
    let coreCount = ProcessInfo.processInfo.activeProcessorCount
    let size = max(1, min(max(array.count / max(coreCount, 1), minChunkSize), maxChunkSize))
    return stride(from: 0, to: array.count, by: size).map { Array(array[$0..<min($0 + size, array.count)]) }
}

/// The private frameworks are weak-linked: the code that needs one asks here first.
enum PrivateFrameworks {
    static let hasDownloadDirectory: Bool = hasFunction("CKDownloadDirectory")
    static let hasAppStoreDownloads: Bool = hasDownloadDirectory
        && hasClasses(["CKPurchaseController", "CKDownloadQueue", "SSPurchase", "SSDownloadMetadata"])

    private static func hasClasses(_ names: [String]) -> Bool {
        names.allSatisfy { NSClassFromString($0) != nil }
    }

    private static func hasFunction(_ name: String) -> Bool {
        dlsym(UnsafeMutableRawPointer(bitPattern: -2), name) != nil
    }
}

/// `flushBundleCaches`: NSBundle keeps an Info.plist read once; after an update the version
/// read again would be the old one. `_CFBundleFlushBundleCaches` is private: looked up at run
/// time, skipped when absent.
func flushBundleCache(path: String) {
    typealias Flush = @convention(c) (CFBundle) -> Void
    guard let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "_CFBundleFlushBundleCaches"),
          let bundle = CFBundleCreate(nil, URL(fileURLWithPath: path) as CFURL) else { return }
    unsafeBitCast(symbol, to: Flush.self)(bundle)
}

/// `shq` of Logic/Utilities.swift: a value as a single POSIX shell word (single quotes, an
/// embedded single quote escaped). Every path or name put in a command that may run as root
/// goes through it.
func shq(_ value: String) -> String {
    "'" + value.replacingOccurrences(of: "'", with: "'\\''") + "'"
}
