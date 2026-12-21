import Foundation

extension KeyboardAgyRelay {
    static func transcribeRecording(_ file: URL, language: String, fullAccess: Bool, destination: URL?) async throws -> String? {
        guard let destination, fullAccess,
              AgyRelaySettings().recordingURL(keyboard: true, fullAccess: fullAccess) == destination else { return nil }
        return try await RelayTranscription.transcribe(file, language: language, url: destination, keyboard: true)
    }
}
