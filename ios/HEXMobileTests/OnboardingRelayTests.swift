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

    func testSmartRequiresSeparateConsentAndKeyboardAccess() {
        let settings = AgyRelaySettings(defaults: defaults)
        XCTAssertEqual(settings.selectedEngine, .cloudflareWhisper)
        settings.selectedEngine = .agyCli
        XCTAssertTrue(settings.smartInvite.isEmpty)
        settings.smartInvite = "0123456789ABCdef"
        XCTAssertEqual(settings.smartInvite, "0123456789ABCdef")
        settings.appRelayEnabled = true
        settings.keyboardRelayEnabled = true
        settings.selectedEngine = .geminiSmart
        XCTAssertNil(settings.recordingURL(keyboard: false))
        XCTAssertNil(settings.recordingURL(keyboard: true, fullAccess: true))
        defaults.set(true, forKey: AgyRelaySettings.smartAppKey)
        XCTAssertEqual(settings.recordingURL(keyboard: false), AgyRelaySettings.smartEndpoint)
        XCTAssertNil(settings.recordingURL(keyboard: true, fullAccess: true))
        defaults.set(true, forKey: AgyRelaySettings.smartKeyboardKey)
        XCTAssertNil(settings.recordingURL(keyboard: true))
        XCTAssertEqual(settings.recordingURL(keyboard: true, fullAccess: true), AgyRelaySettings.smartEndpoint)
        settings.selectedEngine = .localWhisper
        XCTAssertNil(settings.recordingURL(keyboard: false))
        XCTAssertNil(settings.recordingURL(keyboard: true, fullAccess: true))
    }

    func testSmartReadsPCMAndRejectsSilentWavDespiteNonzeroHeader() throws {
        for sample: UInt8 in [0, 7] {
            let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".wav")
            defer { try? FileManager.default.removeItem(at: url) }
            let pcm = Data(repeating: sample, count: 6402)
            try AgyTranscribeClient.wrapPcmAsWav(pcm).write(to: url)
            if sample == 0 {
                XCTAssertThrowsError(try RelayTranscription.smartPCM(url)) { error in
                    XCTAssertEqual(error as? AgyTranscribeError, .emptyAudio)
                }
            } else {
                XCTAssertEqual(try RelayTranscription.smartPCM(url), pcm)
            }
        }
    }

    func testSmartInviteRejectsSecretsAndPurgesInvalidStoredValues() {
        let settings = AgyRelaySettings(defaults: defaults)
        XCTAssertTrue(AgyRelaySettings.validInviteDraft("0Aa"))
        for code in ["AIza" + String(repeating: "x", count: 35), "000000000000000G",
                     "0123456789ABCDE", "0123456789ABCDEF0", "0123456789ABCDEF\n", "០១២៣"] {
            XCTAssertFalse(AgyRelaySettings.validInvite(code))
            settings.smartInvite = code
            XCTAssertNil(defaults.string(forKey: AgyRelaySettings.smartInviteKey))
            defaults.set(code, forKey: AgyRelaySettings.smartInviteKey)
            XCTAssertTrue(settings.smartInvite.isEmpty)
            XCTAssertNil(defaults.string(forKey: AgyRelaySettings.smartInviteKey))
        }
        XCTAssertFalse(AgyRelaySettings.validInviteDraft("AIza"))
    }

    func testSmartRejectsOtherDestinationsAndUnexpectedEngines() async throws {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [SmartResponseStub.self]
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        for (base, invite, failure) in [
            ("https://example.invalid", "fixture", AgyTranscribeError.invalidURL),
            (AgyRelaySettings.smartBase, "1234567890abcdef", .invalidResponse),
            (AgyRelaySettings.smartBase, "AIza-invalid", .serverError(status: 401, message: "Enter a 16-character hexadecimal SOOR invite.")),
        ] {
            do {
                _ = try await AgyTranscribeClient.transcribeAudio(
                    Data([1, 2]), smart: true, baseHttpsURL: base, inviteCode: invite, session: session
                )
                XCTFail("Expected rejection")
            } catch {
                XCTAssertEqual(error as? AgyTranscribeError, failure)
            }
        }
        let result = try await AgyTranscribeClient.transcribeAudio(
            Data([1, 2]), smart: true, baseHttpsURL: AgyRelaySettings.smartBase, inviteCode: "0123456789ABCdef", session: session
        )
        XCTAssertEqual(result.text, "សួស្តី")
    }

    func testPairingIsNotConsentToUpload() {
        let settings = AgyRelaySettings(defaults: defaults)
        settings.selectedEngine = .agyCli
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
        let started = ContinuousClock.now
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
        XCTAssertGreaterThanOrEqual(started.duration(to: .now), .milliseconds(190))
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

private final class SmartResponseStub: URLProtocol, @unchecked Sendable {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        XCTAssertEqual(request.url, AgyRelaySettings.smartEndpoint)
        let invite = request.value(forHTTPHeaderField: "X-Invite-Code")
        XCTAssertTrue(invite == "0123456789ABCdef" || invite == "1234567890abcdef")
        let body = invite == "1234567890abcdef"
            ? #"{"ok":true,"text":"other engine","engine":"gemini-flash"}"#
            : #"{"ok":true,"text":"សួស្តី","engine":"gemini-smart","model":"gemini-transcribe-live-1"}"#
        let response = HTTPURLResponse(url: AgyRelaySettings.smartEndpoint, statusCode: 200, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}
