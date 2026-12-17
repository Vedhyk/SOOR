// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "SoorDraft",
    platforms: [.macOS(.v13)],
    dependencies: [
        .package(url: "https://github.com/migueldeicaza/SwiftTerm.git", revision: "222bb3b8dfeeb64ebc37873f5564e5fd241fcbb5")
    ],
    targets: [.executableTarget(name: "SoorDraft", dependencies: ["SwiftTerm"])]
)
