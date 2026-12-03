// swift-tools-version:5.10
import Foundation
import PackageDescription

// With only the Command Line Tools, the compiler's plugin server intermittently fails to find the Swift Testing
// macros ("plugin for module 'TestingMacros' not found"); loading the library in-process doesn't. Xcode needs nothing.
// The selected developer dir is DEVELOPER_DIR or what xcode-select points at.
let cltTestingMacros = "/Library/Developer/CommandLineTools/usr/lib/swift/host/plugins/testing/libTestingMacros.dylib"
let developerDir = ProcessInfo.processInfo.environment["DEVELOPER_DIR"]
    ?? (try? FileManager.default.destinationOfSymbolicLink(atPath: "/var/db/xcode_select_link"))
let testSettings: [SwiftSetting] = developerDir == "/Library/Developer/CommandLineTools"
    ? [.unsafeFlags(["-load-plugin-library", cltTestingMacros])] : []

let package = Package(
    name: "Bloatwatch",
    defaultLocalization: "en",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(
            name: "Bloatwatch",
            resources: [.process("Resources")]
        ),
        .testTarget(
            name: "BloatwatchTests",
            dependencies: ["Bloatwatch"],
            swiftSettings: testSettings
        ),
    ]
)
