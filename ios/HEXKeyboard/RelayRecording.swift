import Foundation

/// Only for the keyboard's own closed, 44-byte-header, mono s16le 16 kHz file.
/// A socket belongs to one job so late responses cannot reach the next field.
extension KeyboardAgyRelay {
    static func transcribeRecording(_ file: URL, language: String, fullAccess: Bool) async throws -> String? {
        let settings = AgyRelaySettings()
        guard fullAccess, settings.keyboardRelayEnabled, settings.isPaired,
              settings.selectedEngine == .agyCli,
              let url = AgyRelayRouting.relayURL(baseWssURL: settings.relayBaseWssURL,
                accountID: settings.accountID, token: settings.token), url.scheme == "wss" else { return nil }
        try Task.checkCancellation()
        let session = URLSession(configuration: .ephemeral)
        let socket = session.webSocketTask(with: url)
        socket.maximumMessageSize = 65536
        socket.resume()
        defer { socket.cancel(with: .goingAway, reason: nil); session.invalidateAndCancel() }
        return try await withTaskCancellationHandler {
            do {
                guard let first = try await response(socket, timeout: 4), first.type == "status",
                      first.status == .ready else { return nil }
                let input = try FileHandle(forReadingFrom: file)
                defer { try? input.close() }
                try input.seek(toOffset: 44)
                let start = try JSONEncoder().encode(AgyRelayMessage.start(lang: language))
                try await socket.send(.string(String(decoding: start, as: UTF8.self)))
                while let chunk = try input.read(upToCount: 3200), !chunk.isEmpty {
                    try Task.checkCancellation()
                    try await socket.send(.data(chunk))
                    try await Task.sleep(for: .microseconds(chunk.count * 1_000_000 / 32000))
                }
                try await socket.send(.string(#"{"type":"stop"}"#))
                let deadline = ContinuousClock.now + .seconds(20)
                while ContinuousClock.now < deadline, let message = try await response(socket, timeout: 20) {
                    if message.type == "final" { return message.text }
                    if message.type == "error" || message.status == .desktopOffline { return nil }
                }
                return nil
            } catch {
                try Task.checkCancellation()
                return nil
            }
        } onCancel: {
            socket.cancel(with: .goingAway, reason: nil)
        }
    }

    private static func response(_ socket: URLSessionWebSocketTask, timeout: Int) async throws -> AgyRelayMessage? {
        let timer = Task {
            try await Task.sleep(for: .seconds(timeout))
            socket.cancel(with: .goingAway, reason: nil)
        }
        defer { timer.cancel() }
        guard case .string(let raw) = try await socket.receive() else { return nil }
        return try JSONDecoder().decode(AgyRelayMessage.self, from: Data(raw.utf8))
    }
}
