import Foundation

/// Response returned by `POST /v1/transcribe` on the SOOR Cloudflare Worker.
struct AgyTranscribeResult: Equatable {
    let text: String
    let engine: String
    let model: String
    let lang: String
}

enum AgyTranscribeError: LocalizedError, Equatable {
    case invalidURL
    case emptyAudio
    case rateLimited
    case serverError(status: Int, message: String)
    case invalidResponse

    var errorDescription: String? {
        switch self {
        case .invalidURL:
            "Invalid transcription endpoint URL."
        case .emptyAudio:
            "No audio recorded."
        case .rateLimited:
            "Cloud transcription limit reached; try again shortly."
        case let .serverError(_, message):
            message
        case .invalidResponse:
            "Invalid response from transcription server."
        }
    }
}

/// Zero-dependency client for SOOR's PC-free cloud transcription endpoint
/// (`POST https://soor-agy-relay.soor-kh.workers.dev/v1/transcribe`).
enum AgyTranscribeClient {
    static let defaultEndpointURL = URL(string: "\(AgyRelaySettings.defaultRelayHttpsURL)/v1/transcribe")!
    static let defaultSampleRate = 16_000

    /// Wraps raw 16 kHz mono 16-bit signed little-endian PCM bytes in a minimal WAV container.
    static func wrapPcmAsWav(_ pcmData: Data, sampleRate: Int = defaultSampleRate) -> Data {
        let channels: UInt16 = 1
        let bitsPerSample: UInt16 = 16
        let byteRate = UInt32(sampleRate) * UInt32(channels) * UInt32(bitsPerSample / 8)
        let blockAlign = channels * (bitsPerSample / 8)
        let dataSize = UInt32(pcmData.count)
        let chunkSize = 36 + dataSize

        var wav = Data(capacity: 44 + pcmData.count)
        wav.append(contentsOf: "RIFF".utf8)
        wav.append(littleEndian: chunkSize)
        wav.append(contentsOf: "WAVE".utf8)
        wav.append(contentsOf: "fmt ".utf8)
        wav.append(littleEndian: UInt32(16))
        wav.append(littleEndian: UInt16(1)) // PCM
        wav.append(littleEndian: channels)
        wav.append(littleEndian: UInt32(sampleRate))
        wav.append(littleEndian: byteRate)
        wav.append(littleEndian: blockAlign)
        wav.append(littleEndian: bitsPerSample)
        wav.append(contentsOf: "data".utf8)
        wav.append(littleEndian: dataSize)
        wav.append(pcmData)
        return wav
    }

    static func transcribePcm(
        _ pcmData: Data,
        sampleRate: Int = defaultSampleRate,
        lang: String = "km-en",
        baseHttpsURL: String = AgyRelaySettings.defaultRelayHttpsURL,
        inviteCode: String? = nil,
        session: URLSession = .shared
    ) async throws -> AgyTranscribeResult {
        guard !pcmData.isEmpty else { throw AgyTranscribeError.emptyAudio }
        let wav = wrapPcmAsWav(pcmData, sampleRate: sampleRate)
        return try await transcribeAudio(
            wav,
            mimeType: "audio/wav",
            lang: lang,
            baseHttpsURL: baseHttpsURL,
            inviteCode: inviteCode,
            session: session
        )
    }

    static func transcribeAudio(
        _ audioData: Data,
        mimeType: String = "audio/wav",
        smart: Bool = false,
        lang: String = "km-en",
        baseHttpsURL: String = AgyRelaySettings.defaultRelayHttpsURL,
        inviteCode: String? = nil,
        session: URLSession = .shared
    ) async throws -> AgyTranscribeResult {
        guard !audioData.isEmpty else { throw AgyTranscribeError.emptyAudio }
        var trimmed = baseHttpsURL.trimmingCharacters(in: .whitespacesAndNewlines)
        while trimmed.hasSuffix("/") { trimmed.removeLast() }
        guard let url = URL(string: "\(trimmed)/v1/transcribe") else {
            throw AgyTranscribeError.invalidURL
        }

        guard !smart || url == AgyRelaySettings.smartEndpoint else {
            throw AgyTranscribeError.invalidURL
        }
        if smart && !AgyRelaySettings.validInvite(inviteCode ?? "") {
            throw AgyTranscribeError.serverError(status: 401, message: "Enter a 16-character hexadecimal SOOR invite.")
        }
        var request = URLRequest(url: url, timeoutInterval: smart ? 90 : 30)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("1", forHTTPHeaderField: "X-SOOR-Contract")
        if let code = inviteCode?.trimmingCharacters(in: .whitespacesAndNewlines), !code.isEmpty {
            request.setValue(code, forHTTPHeaderField: "X-Invite-Code")
        }

        var payload: [String: String] = [
            "audioBase64": audioData.base64EncodedString(),
            "mimeType": mimeType,
            "lang": lang,
        ]
        if smart { payload["provider"] = "gemini-smart" }
        request.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let (data, response) = try await session.data(for: request, delegate: smart ? SmartNoRedirect() : nil)
        guard let http = response as? HTTPURLResponse else {
            throw AgyTranscribeError.invalidResponse
        }

        let json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        if http.statusCode == 429 {
            throw AgyTranscribeError.rateLimited
        }
        guard http.statusCode == 200,
              json?["ok"] as? Bool == true,
              let text = json?["text"] as? String else {
            let message = (json?["error"] as? String) ?? "HTTP \(http.statusCode)"
            throw AgyTranscribeError.serverError(status: http.statusCode, message: message)
        }

        if smart && (json?["engine"] as? String != "gemini-smart" || json?["model"] as? String != "gemini-transcribe-live-1") {
            throw AgyTranscribeError.invalidResponse
        }
        return AgyTranscribeResult(
            text: text,
            engine: (json?["engine"] as? String) ?? "gemini-flash",
            model: (json?["model"] as? String) ?? "",
            lang: (json?["lang"] as? String) ?? lang
        )
    }
}

/// Keep both the test invite and speech on the explicitly selected endpoint.
private final class SmartNoRedirect: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

private extension Data {
    mutating func append<T: FixedWidthInteger>(littleEndian value: T) {
        var le = value.littleEndian
        Swift.withUnsafeBytes(of: &le) { append(contentsOf: $0) }
    }
}
