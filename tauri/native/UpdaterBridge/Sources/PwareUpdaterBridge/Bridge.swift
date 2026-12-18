//
//  Bridge.swift
//  PwareUpdaterBridge
//
//  The C functions the Rust side calls (app/src/updater_bridge.rs, through dlopen). Text goes
//  both ways as UTF-8 JSON; every returned text is freed with `pware_bridge_free`. The
//  functions that check or install block the calling thread until they are done: they must
//  never be called on the main thread, where Sparkle and the App Store observers run.
//

import Foundation

/// A line for the debug console.
public typealias PwareLogCallback = @convention(c) (UnsafePointer<CChar>) -> Void
/// A root command behind the administrator prompt: returns `{"ok": Bool, "output": String}`
/// allocated with malloc (freed here).
public typealias PwarePrivilegedCallback = @convention(c) (UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>?
/// The progress of an installation: the context given, a fraction from 0 to 1, a status.
public typealias PwareProgressCallback = @convention(c) (UnsafeMutableRawPointer?, Double, UnsafePointer<CChar>) -> Void

enum Bridge {
    nonisolated(unsafe) static var logCallback: PwareLogCallback?
    nonisolated(unsafe) static var privilegedCallback: PwarePrivilegedCallback?

    static func log(_ text: String) {
        guard let callback = logCallback else { return }
        text.withCString { callback($0) }
    }

    static func privileged(_ command: String) -> (Bool, String) {
        guard let callback = privilegedCallback,
              let answer = command.withCString({ callback($0) }) else { return (false, "No administrator prompt") }
        defer { free(answer) }
        guard let object = try? JSONSerialization.jsonObject(with: Data(String(cString: answer).utf8)) as? [String: Any] else {
            return (false, "")
        }
        return (object["ok"] as? Bool ?? false, object["output"] as? String ?? "")
    }

    static func output<T: Encodable>(_ value: T) -> UnsafeMutablePointer<CChar>? {
        let data = (try? JSONEncoder().encode(value)) ?? Data("null".utf8)
        return strdup(String(decoding: data, as: UTF8.self))
    }

    static func input<T: Decodable>(_ text: UnsafePointer<CChar>, as type: T.Type) -> T? {
        try? JSONDecoder().decode(type, from: Data(String(cString: text).utf8))
    }

    /// Waits for an async job on a thread that is not the main one.
    static func wait<T>(_ job: @escaping @Sendable () async -> T) -> T {
        let semaphore = DispatchSemaphore(value: 0)
        let box = Box<T>()
        Task.detached {
            box.value = await job()
            semaphore.signal()
        }
        semaphore.wait()
        return box.value!
    }
}

private final class Box<T>: @unchecked Sendable {
    var value: T?
}

/// The result of an installation.
private struct Outcome: Encodable {
    let ok: Bool
    let error: String?
}

@_cdecl("pware_bridge_version")
public func pware_bridge_version() -> Int32 {
    1
}

@_cdecl("pware_bridge_init")
public func pware_bridge_init(_ log: PwareLogCallback, _ privileged: PwarePrivilegedCallback) {
    Bridge.logCallback = log
    Bridge.privilegedCallback = privileged
}

@_cdecl("pware_bridge_free")
public func pware_bridge_free(_ text: UnsafeMutablePointer<CChar>?) {
    free(text)
}

// MARK: - Sparkle

private struct SparkleCheckRequest: Decodable {
    let apps: [SparkleApp]
    let includePreReleases: Bool
}

/// `{"apps": [{path, name, version, build}], "includePreReleases": Bool}` →
/// `[{path, token, version, build, title, description, notesLink, date, isPreRelease}]`.
@_cdecl("pware_sparkle_check")
public func pware_sparkle_check(_ request: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    guard let request = Bridge.input(request, as: SparkleCheckRequest.self) else { return Bridge.output([SparkleFound]()) }
    return Bridge.output(SparkleBridge.check(apps: request.apps, includePreReleases: request.includePreReleases))
}

private struct SparkleInstallRequest: Decodable {
    let path: String
    let token: String
    let includePreReleases: Bool
}

/// `{"path", "token", "includePreReleases"}` → `{"ok", "error"}`, progress on the way.
@_cdecl("pware_sparkle_install")
public func pware_sparkle_install(_ request: UnsafePointer<CChar>, _ progress: PwareProgressCallback, _ context: UnsafeMutableRawPointer?) -> UnsafeMutablePointer<CChar>? {
    guard let request = Bridge.input(request, as: SparkleInstallRequest.self) else {
        return Bridge.output(Outcome(ok: false, error: "Invalid request"))
    }
    guard let item = SparkleBridge.item(request.token) else {
        return Bridge.output(Outcome(ok: false, error: "The update is no longer known: check again"))
    }
    let semaphore = DispatchSemaphore(value: 0)
    let box = Box<String?>()
    let report: (Double, String) -> Void = { fraction, status in status.withCString { progress(context, fraction, $0) } }
    DispatchQueue.main.async {
        guard let installer = SparkleInstaller(path: request.path, item: item, includePreReleases: request.includePreReleases,
                                               progress: report, completion: { error in
            box.value = error
            semaphore.signal()
        }) else {
            box.value = "Could not read the app at \(request.path)"
            semaphore.signal()
            return
        }
        installer.start()
    }
    semaphore.wait()
    let error = box.value ?? nil
    return Bridge.output(Outcome(ok: error == nil, error: error))
}

// MARK: - App Store

@_cdecl("pware_appstore_available")
public func pware_appstore_available() -> Bool {
    PrivateFrameworks.hasAppStoreDownloads
}

private struct AppStoreUpdateRequest: Decodable {
    let adamID: UInt64
    let path: String
    let ios: Bool
}

/// `{"adamID", "path", "ios"}` → `{"ok", "error"}`; the statuses of AppStoreUpdater
/// ("Downloading...", "Installing...", "Completed", "Already up to date"…) come with the
/// progress.
@_cdecl("pware_appstore_update")
public func pware_appstore_update(_ request: UnsafePointer<CChar>, _ progress: PwareProgressCallback, _ context: UnsafeMutableRawPointer?) -> UnsafeMutablePointer<CChar>? {
    guard let request = Bridge.input(request, as: AppStoreUpdateRequest.self) else {
        return Bridge.output(Outcome(ok: false, error: "Invalid request"))
    }
    nonisolated(unsafe) let context = context
    let error: String? = Bridge.wait {
        do {
            try await AppStoreUpdater.shared.updateApp(
                adamID: request.adamID, appPath: URL(fileURLWithPath: request.path), isIOSApp: request.ios
            ) { fraction, status in
                status.withCString { progress(context, fraction, $0) }
            }
            return nil
        } catch {
            return error.localizedDescription
        }
    }
    return Bridge.output(Outcome(ok: error == nil, error: error))
}

/// `AppStoreReset.reset()` → `{"ok", "error"}`.
@_cdecl("pware_appstore_reset")
public func pware_appstore_reset() -> UnsafeMutablePointer<CChar>? {
    let result: String? = Bridge.wait {
        switch await AppStoreReset.reset() {
        case .success: return nil
        case .failure(let message): return message
        }
    }
    return Bridge.output(Outcome(ok: result == nil, error: result))
}
