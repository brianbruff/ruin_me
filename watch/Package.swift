// swift-tools-version: 5.9
// Only for `swift test`: the app's Xcode project compiles the same sources itself.
import PackageDescription

let package = Package(
    name: "FeedCore",
    platforms: [.macOS(.v13), .watchOS(.v10)],
    targets: [
        .target(name: "FeedCore"),
        .testTarget(name: "FeedCoreTests", dependencies: ["FeedCore"]),
    ]
)
