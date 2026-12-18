//
//  FinderOpen.swift
//  Finder extension of the Rust + Tauri PwareCleaner (step 0: feasibility proof).
//
//  An app extension (.appex) cannot be produced by Tauri, so this one stays in Swift. It is
//  built by scripts/build-finder-extension.sh and copied into Contents/PlugIns.
//  Derived from FinderOpen/FinderOpen.swift.
//  Modified from Pearcleaner for PwareCleaner.
//

import Cocoa
import FinderSync

class FinderOpen: FIFinderSync {

    override init() {
        super.init()
        FIFinderSyncController.default().directoryURLs = Set([URL(fileURLWithPath: "/")])
    }

    override func menu(for menuKind: FIMenuKind) -> NSMenu {
        let menu = NSMenu(title: "")
        guard menuKind == .contextualMenuForItems,
              let items = FIFinderSyncController.default().selectedItemURLs(),
              items.count == 1, items.first?.pathExtension == "app" else {
            return menu
        }
        menu.addItem(NSMenuItem(title: "PwareCleaner Uninstall", action: #selector(openInApp), keyEquivalent: ""))
        return menu
    }

    @objc func openInApp(_ sender: AnyObject?) {
        guard let item = FIFinderSyncController.default().selectedItemURLs()?.first else { return }
        var components = URLComponents()
        components.scheme = "pwarecleaner"
        components.host = "openApp"
        components.queryItems = [URLQueryItem(name: "path", value: item.path)]
        if let link = components.url {
            NSWorkspace.shared.open(link)
        }
    }
}
