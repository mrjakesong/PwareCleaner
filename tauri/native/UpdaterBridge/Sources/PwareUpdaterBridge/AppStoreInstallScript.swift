//
//  AppStoreInstallScript.swift
//  PwareCleaner
//
//  The two root commands of an App Store update installed by hand (AppStoreUpdater): the
//  package given to /usr/sbin/installer, and the receipt copied into the installed app.
//
//  Foundation only: compiled as is by the unit checks (Tests/unit/run.sh appstoreinstall).
//  Copied from PwareCleaner/Logic/AppsUpdater into the Swift bridge of the Rust version (tauri/native/UpdaterBridge).
//

import Foundation

enum AppStoreInstallScript {

    /// `text` as one word for /bin/sh, whatever it holds.
    static func shellQuoted(_ text: String) -> String {
        "'" + text.replacingOccurrences(of: "'", with: "'\\''") + "'"
    }

    /// Where root makes its working folder: /private/tmp keeps each account from renaming or
    /// removing what another one created there, and `mktemp -d` makes a folder with a name
    /// that cannot be guessed, which only its owner (root) can enter.
    static let rootWorkTemplate = "/private/tmp/pwarecleaner-appstore.XXXXXXXX"

    /// What /usr/sbin/pkgutil reports for a package distributed by Apple: an App Store
    /// download, or Apple's own software. A package signed by anyone else, with a developer
    /// certificate for instance, is not installed.
    static let acceptedSignaturePattern = "Status: signed (by Apple for the App Store|Apple Software) *$"

    /// Start of both commands: a subshell, so that the command reports its status to the caller
    /// without ending the shell that runs it (runWithAdminPrompt reads the status on a line
    /// printed afterwards), and a working folder that is removed however the command ends,
    /// interrupted or not.
    private static func opening(workTemplate: String) -> String {
        // Signals are set aside while the folder is made, so that its name is known when the
        // command is interrupted; from then on an interruption ends it, which removes the folder.
        "( WORK= ; trap '[ -z \"$WORK\" ] || /bin/rm -rf \"$WORK\"' EXIT ; trap \"\" HUP INT TERM"
            + " ; WORK=$(/usr/bin/mktemp -d \(shellQuoted(workTemplate)))"
            + " ; MADE=$? ; trap 'trap \"\" HUP INT TERM ; exit 1' HUP INT TERM ; [ \"$MADE\" -eq 0 ]"
    }

    /// Installs the package of an App Store update.
    ///
    /// The package waits in the user's temporary folder, where any program of the user can
    /// replace it, and a package runs its scripts as root. It used to be given to the
    /// installer as it was. Root now takes a copy of its own (a symbolic link is not followed)
    /// in a folder only root can enter, checks the signature of that copy and installs it.
    ///
    /// The copy is a clone (`cp -c`): made at once, it takes no room on the disk (a package
    /// can weigh several gigabytes) and no longer changes when the original does. Where a
    /// clone cannot be made (another volume), `cp` makes a plain copy by itself.
    static func installCommand(pkgPath: String, workTemplate: String = rootWorkTemplate,
                               pkgutil: String = "/usr/sbin/pkgutil", installer: String = "/usr/sbin/installer") -> String {
        let copy = "\"$WORK\"/update.pkg"
        return opening(workTemplate: workTemplate)
            + " && /bin/cp -c -P \(shellQuoted(pkgPath)) \(copy)"
            + " && [ -f \(copy) ] && [ ! -L \(copy) ]"
            + " && { \(shellQuoted(pkgutil)) --check-signature \(copy) | /usr/bin/grep -Eq \(shellQuoted(acceptedSignaturePattern))"
            + " || { echo 'The package is not signed by Apple for the App Store: not installed.' ; false ; } ; }"
            + " && \(shellQuoted(installer)) -pkg \(copy) -target / )"
    }

    /// Copies the App Store receipt into an installed app that belongs to root
    /// (`Contents/_MASReceipt/receipt`, readable by everyone, owned by root). For an app that
    /// belongs to the user, see `receiptWriter` and `copyReceiptAsUser`.
    ///
    /// The receipt also waits in the user's temporary folder. Root used to copy whatever was
    /// at that path: with a link put there, a file only root can read ended up in the app,
    /// where everyone can read it; and a link in place of the app or of its receipt folder
    /// sent the copy elsewhere. Now:
    ///  - the receipt is copied, without following a link, into a folder only root can enter,
    ///    and must be a plain file that belongs to the user (`userID`): a file the user could
    ///    read anyway;
    ///  - the script enters `<app>/Contents` and checks where it really is (`appPath`, given
    ///    with its links resolved), that it belongs to root and that nobody else can write
    ///    there; from then on it works in that folder, which no other account can change.
    /// A refusal prints its reason.
    ///
    /// `rootOwner` and `rootGroup` are root's. The unit checks, which do not run as root,
    /// pass their own user.
    static func receiptCommand(receiptPath: String, appPath: String, userID: uid_t, workTemplate: String = rootWorkTemplate,
                               rootOwner: String = "0", rootGroup: String = "0") -> String {
        let contents = appPath + "/Contents"
        let copy = "\"$WORK\"/receipt"
        let owner = shellQuoted(rootOwner)
        return opening(workTemplate: workTemplate)
            + " && { /bin/cp -Pp \(shellQuoted(receiptPath)) \(copy)"
            + " && [ -f \(copy) ] && [ ! -L \(copy) ] && [ \"$(/usr/bin/stat -f %u \(copy))\" = \(shellQuoted(String(userID))) ]"
            + " || { echo 'The receipt is not a plain file of the user: not copied.' ; false ; } ; }"
            + " && { [ ! -L \(shellQuoted(appPath)) ] && cd -P \(shellQuoted(contents))"
            + " && [ \"$(/bin/pwd -P)\" = \(shellQuoted(contents)) ]"
            + " && case \"$(/usr/bin/stat -f %u:%Lp .)\" in \(owner):*[2367]?|\(owner):*[2367]) false ;; \(owner):*) true ;; *) false ;; esac"
            + " && /bin/mkdir -p _MASReceipt && [ ! -L _MASReceipt ]"
            + " || { echo 'The app is not a folder that only root can change: receipt not copied.' ; false ; } ; }"
            + " && /bin/rm -f _MASReceipt/receipt"
            + " && /bin/cp \(copy) _MASReceipt/receipt && /bin/chmod 644 _MASReceipt/receipt"
            + " && /usr/sbin/chown \(shellQuoted(rootOwner + ":" + rootGroup)) _MASReceipt/receipt )"
    }

    // MARK: - Who writes the receipt

    /// Who copies the receipt into the installed app.
    enum ReceiptWriter: Equatable {
        /// Root, with `receiptCommand`: the app belongs to root, like every app installed by
        /// the App Store in /Applications.
        case root
        /// The app itself, as the user, with `copyReceiptAsUser`: the app belongs to the user
        /// (in ~/Applications for instance) and no administrator right is needed.
        case user
        /// Nobody: the app is not there, belongs to another account, or its `Contents` can be
        /// written by its group or by everyone.
        case nobody
    }

    /// Root never writes into a folder another account can change: a link put there in place
    /// of the receipt folder would send a file written by root anywhere on the disk. In an
    /// app that belongs to the user, the user writes the receipt.
    static func receiptWriter(contentsOwner: uid_t, contentsMode: mode_t, userID: uid_t) -> ReceiptWriter {
        guard contentsMode & 0o022 == 0 else { return .nobody }
        if contentsOwner == 0 { return .root }
        return contentsOwner == userID ? .user : .nobody
    }

    /// The same, read from `<appPath>/Contents` (a real folder, not a symbolic link).
    static func receiptWriter(appPath: String, userID: uid_t) -> ReceiptWriter {
        var info = stat()
        guard lstat(appPath + "/Contents", &info) == 0, (info.st_mode & S_IFMT) == S_IFDIR else { return .nobody }
        return receiptWriter(contentsOwner: info.st_uid, contentsMode: info.st_mode & 0o7777, userID: userID)
    }

    /// Copies the receipt into an app that belongs to the user, as the user. No symbolic link
    /// is followed, neither at the receipt nor at the app's `Contents` or `_MASReceipt`.
    /// Returns nil when the receipt is in place, otherwise what went wrong.
    static func copyReceiptAsUser(receiptPath: String, appPath: String) -> String? {
        let source = open(receiptPath, O_RDONLY | O_NOFOLLOW | O_CLOEXEC)
        guard source >= 0 else { return "the receipt cannot be opened (a symbolic link is not accepted): \(String(cString: strerror(errno)))" }
        defer { close(source) }
        var info = stat()
        guard fstat(source, &info) == 0, (info.st_mode & S_IFMT) == S_IFREG else { return "the receipt is not a plain file" }
        guard info.st_size <= 16 * 1024 * 1024 else { return "the receipt is too large" }
        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 65536)
        while true {
            let count = read(source, &buffer, buffer.count)
            if count < 0 && errno == EINTR { continue }
            guard count >= 0 else { return "the receipt cannot be read: \(String(cString: strerror(errno)))" }
            if count == 0 { break }
            data.append(contentsOf: buffer[0..<count])
        }

        let contents = open(appPath + "/Contents", O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
        guard contents >= 0 else { return "the Contents folder of the app cannot be opened: \(String(cString: strerror(errno)))" }
        defer { close(contents) }
        if mkdirat(contents, "_MASReceipt", 0o755) != 0 && errno != EEXIST {
            return "the receipt folder cannot be created: \(String(cString: strerror(errno)))"
        }
        let folder = openat(contents, "_MASReceipt", O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
        guard folder >= 0 else { return "the receipt folder cannot be opened (a symbolic link is not accepted): \(String(cString: strerror(errno)))" }
        defer { close(folder) }

        if unlinkat(folder, "receipt", 0) != 0 && errno != ENOENT {
            return "the former receipt cannot be removed: \(String(cString: strerror(errno)))"
        }
        let destination = openat(folder, "receipt", O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0o644)
        guard destination >= 0 else { return "the receipt cannot be created in the app: \(String(cString: strerror(errno)))" }
        defer { close(destination) }
        let written = data.withUnsafeBytes { bytes -> Bool in
            var done = 0
            while done < bytes.count {
                let count = write(destination, bytes.baseAddress! + done, bytes.count - done)
                if count < 0 && errno == EINTR { continue }
                guard count > 0 else { return false }
                done += count
            }
            return true
        }
        guard written else { return "the receipt cannot be written in the app: \(String(cString: strerror(errno)))" }
        guard fchmod(destination, 0o644) == 0 else { return "the receipt cannot be made readable: \(String(cString: strerror(errno)))" }
        return nil
    }
}
