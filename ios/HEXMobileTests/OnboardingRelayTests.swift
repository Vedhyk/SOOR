import XCTest
@testable import HEX

final class OnboardingRelayTests: XCTestCase {
    private var suiteName: String!
    private var defaults: UserDefaults!

    override func setUp() async throws {
        suiteName = "OnboardingRelayTests-\(UUID().uuidString)"
        defaults = UserDefaults(suiteName: suiteName)!
        defaults.removePersistentDomain(forName: suiteName)
    }

    override func tearDown() async throws {
        defaults.removePersistentDomain(forName: suiteName)
    }

    func testPairingIsNotConsentToUpload() {
        let settings = AgyRelaySettings(defaults: defaults)
        settings.relayBaseWssURL = "wss://example.invalid"
        settings.accountID = "test-account"
        settings.token = "fixture"
        XCTAssertNil(settings.recordingURL(keyboard: false))
        XCTAssertNil(settings.recordingURL(keyboard: true, fullAccess: true))
        settings.appRelayEnabled = true
        XCTAssertNotNil(settings.recordingURL(keyboard: false))
        XCTAssertNil(settings.recordingURL(keyboard: true, fullAccess: true))
        settings.keyboardRelayEnabled = true
        XCTAssertNil(settings.recordingURL(keyboard: true))
        XCTAssertNotNil(settings.recordingURL(keyboard: true, fullAccess: true))
        settings.selectedEngine = .localParakeet
        XCTAssertNil(settings.recordingURL(keyboard: false))
        settings.selectedEngine = .agyCli
        settings.accountID = "different-account"
        XCTAssertFalse(settings.appRelayEnabled)
        XCTAssertFalse(settings.keyboardRelayEnabled)
    }

    func testDesktopRouteBypassesOnlyLocalSpeechRequirements() {
        LanguageSettings(defaults: defaults).markKeyboardNeedsHex(unavailable: true)
        let route = KeyboardSelfDictation(defaults: defaults)
        XCTAssertEqual(route.handoffReason(osMajorVersion: 26), .languageUnavailable)
        XCTAssertNil(route.handoffReason(osMajorVersion: 26, usesDesktop: true))
        XCTAssertEqual(route.handoffReason(osMajorVersion: 26, hasMemoryToStart: false, usesDesktop: true), .memory)
        XCTAssertEqual(route.handoffReason(osMajorVersion: 18, usesDesktop: true), .openedHex)
    }

    func testRelayLanguageNormalization() {
        XCTAssertEqual(RelayTranscription.languageCode("km-KH"), "km")
        XCTAssertEqual(RelayTranscription.languageCode("en_US"), "en")
        XCTAssertEqual(RelayTranscription.languageCode("fr"), "auto")
    }

    @MainActor
    func testFullAccessSurvivesForegroundAndTracksRevocation() {
        let bridge = KeyboardBridge(defaults: defaults)
        let monitor = KeyboardSetupMonitor(bridge: bridge, activeSince: 100)
        bridge.recordFullAccess(.init(isOn: true, at: 101, launchedAt: 100))
        monitor.cameToForeground(at: 102)
        XCTAssertTrue(monitor.keyboardReady)
        bridge.recordFullAccess(.init(isOn: false, at: 103, launchedAt: 103))
        monitor.refresh()
        XCTAssertFalse(monitor.keyboardReady)
        bridge.recordFullAccess(.init(isOn: true, at: 104, launchedAt: 104))
        monitor.refresh()
        XCTAssertTrue(monitor.keyboardReady)
    }

    func testRecordingExchangeSendsOnlyPCMAndReturnsFinal() async throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".wav")
        defer { try? FileManager.default.removeItem(at: url) }
        let file = try KeyboardPCMFile(url: url, inputSampleRate: 16_000)
        let pcm = Data(repeating: 7, count: 6402)
        file.append(pcm)
        _ = try file.finish()
        var messages = [AgyRelayMessage(type: "status", status: .ready),
                        AgyRelayMessage(type: "live", text: "partial"),
                        AgyRelayMessage(type: "final", text: "សួស្តី")]
        var frames = Data()
        var controls: [String] = []
        let text = try await RelayTranscription.exchange(url, language: "km", isAuthorized: { true }, send: { frame in
            switch frame {
            case .string(let raw):
                let message = try JSONDecoder().decode(AgyRelayMessage.self, from: Data(raw.utf8))
                if message.type == "start" { XCTAssertEqual(message.lang, "km") }
                controls.append(message.type)
            case .data(let data):
                XCTAssertLessThanOrEqual(data.count, 3200)
                frames.append(data)
            @unknown default: XCTFail("Unexpected frame")
            }
        }, receive: { _ in messages.isEmpty ? nil : messages.removeFirst() })
        XCTAssertEqual(text, "សួស្តី")
        XCTAssertEqual(controls, ["start", "stop"])
        XCTAssertEqual(frames, pcm)
    }

    func testOfflineDesktopReceivesNoRecording() async throws {
        do {
            _ = try await RelayTranscription.exchange(URL(fileURLWithPath: "/unused"), language: "auto",
                isAuthorized: { true }, send: { _ in XCTFail("Sent before ready") },
                receive: { _ in AgyRelayMessage(type: "status", status: .desktopOffline) })
            XCTFail("Expected offline failure")
        } catch RelayFailure.unavailable {}
    }
}
