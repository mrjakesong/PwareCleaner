// swift-tools-version: 5.10
// The Swift bridge of the Rust version: Sparkle (third-party apps' updates) and the App Store's
// private frameworks (CommerceKit, StoreFoundation), as a dynamic library the app loads with
// dlopen. Built by scripts/build-updater-bridge.sh.

import PackageDescription

let root = String(#filePath.dropLast("/Package.swift".count))

let package = Package(
    name: "PwareUpdaterBridge",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "PwareUpdaterBridge", type: .dynamic, targets: ["PwareUpdaterBridge"]),
    ],
    dependencies: [
        // The version the Swift app uses (PwareCleaner.xcodeproj, Package.resolved).
        .package(url: "https://github.com/sparkle-project/Sparkle", exact: "2.10.1"),
    ],
    targets: [
        .target(
            name: "PwareUpdaterBridge",
            dependencies: [.product(name: "Sparkle", package: "Sparkle")],
            swiftSettings: [
                .unsafeFlags([
                    "-Xcc", "-fmodule-map-file=\(root)/PrivateFrameworks/CommerceKit/module.modulemap",
                    "-Xcc", "-fmodule-map-file=\(root)/PrivateFrameworks/StoreFoundation/module.modulemap",
                ]),
            ],
            linkerSettings: [
                // Weak: the library still loads on a macOS without these private frameworks
                // (PrivateFrameworks.hasAppStoreDownloads then says so). SwiftPM already gives
                // the library the rpath @loader_path, where Sparkle.framework is put next to it.
                .unsafeFlags([
                    "-F/System/Library/PrivateFrameworks",
                    "-Xlinker", "-weak_framework", "-Xlinker", "CommerceKit",
                    "-Xlinker", "-weak_framework", "-Xlinker", "StoreFoundation",
                    "-Xlinker", "-install_name", "-Xlinker", "@rpath/libPwareUpdaterBridge.dylib",
                ]),
            ]
        ),
    ],
    swiftLanguageVersions: [.v5]
)
