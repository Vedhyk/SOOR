import AVFAudio
import Foundation

enum RelayFailure: LocalizedError {
    case unavailable
    var errorDescription: String? {
        String(localized: "SOOR could not reach your desktop. Check its connection or turn off desktop dictation to use this iPhone.", bundle: InterfaceLanguage.bundle)
    }
}

/// One socket per finished recording. Both capture backends write mono 16 kHz WAV.
/// Read the actual container metadata (AVAudioRecorder headers can include extra chunks).
nonisolated enum RelayTranscription {
    static func languageCode(_ identifier: String) -> String {
        switch identifier.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).first {
        case "km": "km"
        case "en": "en"
        default: "auto"
        }
    }

    static func transcribe(_ file: URL, language identifier: String, url: URL, keyboard: Bool) async throws -> String {
        try Task.checkCancellation()
        if url == AgyRelaySettings.cloudEndpoint {
            let pcm = try smartPCM(file)
            try Task.checkCancellation()
            guard AgyRelaySettings().recordingURL(keyboard: keyboard, fullAccess: true) == url else {
                throw CancellationError()
            }
            let result = try await AgyTranscribeClient.transcribeAudio(
                AgyTranscribeClient.wrapPcmAsWav(pcm), smart: false, lang: "km-en",
                baseHttpsURL: AgyRelaySettings.defaultRelayHttpsURL, inviteCode: nil
            )
            try Task.checkCancellation()
            return result.text
        }
        if url == AgyRelaySettings.smartEndpoint {
            let invite = AgyRelaySettings().smartInvite
            guard !invite.isEmpty else {
                throw AgyTranscribeError.serverError(status: 401, message: "Enter the SMART test invite code in SOOR voice settings.")
            }
            let pcm = try smartPCM(file)
            try Task.checkCancellation()
            guard AgyRelaySettings().recordingURL(keyboard: keyboard, fullAccess: true) == url else {
                throw CancellationError()
            }
            let result = try await AgyTranscribeClient.transcribeAudio(
                AgyTranscribeClient.wrapPcmAsWav(pcm), smart: true, lang: "km-en",
                baseHttpsURL: AgyRelaySettings.smartBase, inviteCode: invite
            )
            try Task.checkCancellation()
            return result.text
        }
        let language = languageCode(identifier)
        let session = URLSession(configuration: .ephemeral)
        let socket = session.webSocketTask(with: url)
        socket.maximumMessageSize = 65536
        socket.resume()
        defer { socket.cancel(with: .goingAway, reason: nil); session.invalidateAndCancel() }
        let relayResult: String? = await withTaskCancellationHandler {
            do {
                return try await exchange(file, language: language, isAuthorized: {
                    AgyRelaySettings().recordingURL(keyboard: keyboard, fullAccess: true) == url
                }, send: { try await socket.send($0) }, receive: { try await response(socket, timeout: $0) })
            } catch {
                return nil
            }
        } onCancel: {
            socket.cancel(with: .goingAway, reason: nil)
        }
        try Task.checkCancellation()
        if let relayResult { return relayResult }

        throw RelayFailure.unavailable
    }

    static func smartPCM(_ file: URL) throws -> Data {
        let input = try AVAudioFile(forReading: file, commonFormat: .pcmFormatInt16, interleaved: false)
        guard input.processingFormat.channelCount == 1, input.processingFormat.sampleRate == 16_000,
              let buffer = AVAudioPCMBuffer(pcmFormat: input.processingFormat, frameCapacity: 1600)
        else { throw AgyTranscribeError.emptyAudio }
        guard input.length <= (4 * 1024 * 1024 - 44) / 2 else {
            throw AgyTranscribeError.serverError(status: 413, message: "Recording too long for Gemini SMART.")
        }
        var pcm = Data()
        while input.framePosition < input.length {
            try Task.checkCancellation()
            try input.read(into: buffer, frameCount: 1600)
            guard buffer.frameLength > 0, let samples = buffer.int16ChannelData else {
                throw AgyTranscribeError.emptyAudio
            }
            pcm.append(Data(bytes: samples[0], count: Int(buffer.frameLength) * 2))
        }
        guard pcm.contains(where: { $0 != 0 }) else { throw AgyTranscribeError.emptyAudio }
        return pcm
    }

    static func exchange(
        _ file: URL, language: String,
        isAuthorized: () -> Bool,
        send: (URLSessionWebSocketTask.Message) async throws -> Void,
        receive: (Int) async throws -> AgyRelayMessage?
    ) async throws -> String {
        guard isAuthorized() else { throw RelayFailure.unavailable }
        guard let first = try await receive(4), first.type == "status",
              first.status == .ready else { throw RelayFailure.unavailable }
        let input = try AVAudioFile(forReading: file, commonFormat: .pcmFormatInt16, interleaved: false)
        guard input.processingFormat.channelCount == 1, input.processingFormat.sampleRate == 16_000,
              let buffer = AVAudioPCMBuffer(pcmFormat: input.processingFormat, frameCapacity: 1600)
        else { throw RelayFailure.unavailable }
        let start = try JSONEncoder().encode(AgyRelayMessage.start(lang: language))
        try await send(.string(String(decoding: start, as: UTF8.self)))
        // The CLI consumes a real-time microphone. A burst can overrun the
        // bridge's startup buffer and deliver stop before recording begins.
        let clock = ContinuousClock()
        let started = clock.now
        while input.framePosition < input.length {
            try input.read(into: buffer, frameCount: 1600)
            guard buffer.frameLength > 0, let samples = buffer.int16ChannelData else { throw RelayFailure.unavailable }
            let chunk = Data(bytes: samples[0], count: Int(buffer.frameLength) * 2)
            guard isAuthorized() else {
                throw RelayFailure.unavailable
            }
            try Task.checkCancellation()
            try await send(.data(chunk))
            try await clock.sleep(until: started + .microseconds(input.framePosition * 1_000_000 / 16_000))
        }
        guard isAuthorized() else { throw RelayFailure.unavailable }
        try await send(.string(#"{"type":"stop"}"#))
        let deadline = ContinuousClock.now + .seconds(20)
        while ContinuousClock.now < deadline, let message = try await receive(20) {
            if message.type == "final", let text = message.text {
                try Task.checkCancellation()
                return text
            }
            if message.type == "error" || message.status == .desktopOffline { throw RelayFailure.unavailable }
        }
        throw RelayFailure.unavailable
    }

    private static func response(_ socket: URLSessionWebSocketTask, timeout: Int) async throws -> AgyRelayMessage? {
        let timer = Task {
            try await Task.sleep(for: .seconds(timeout))
            socket.cancel(with: .goingAway, reason: nil)
        }
        defer { timer.cancel() }
        guard case .string(let raw) = try await socket.receive() else { throw RelayFailure.unavailable }
        return try JSONDecoder().decode(AgyRelayMessage.self, from: Data(raw.utf8))
    }
}
