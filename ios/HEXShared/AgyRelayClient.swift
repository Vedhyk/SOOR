import Foundation

/// Lightweight WebSocket client for the SOOR Cloudflare Worker AGY relay (`site/agy-relay-worker.ts`).
/// Zero external dependencies — works inside both `HEXMobile` and `HEXKeyboard` (with Full Access).
@MainActor
final class AgyRelayClient {
    enum Event {
        case status(AgyRelayStatus)
        case live(String)
        case final(String)
        case error(code: String, message: String)
        case disconnected
    }

    var onEvent: ((Event) -> Void)?

    private let session: URLSession
    private var task: URLSessionWebSocketTask?
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    init(session: URLSession = .shared) {
        self.session = session
    }

    func connect(baseWssURL: String, accountID: String, token: String) {
        disconnect()
        guard let url = AgyRelayRouting.relayURL(baseWssURL: baseWssURL, accountID: accountID, token: token) else {
            onEvent?(.error(code: "invalid_url", message: "Invalid relay URL"))
            return
        }
        let socket = session.webSocketTask(with: url)
        task = socket
        socket.resume()
        receiveNext()
    }

    func disconnect() {
        task?.cancel(with: .normalClosure, reason: nil)
        task = nil
    }

    func sendStart(lang: String = "km", style: String? = nil) {
        sendControl(.start(lang: lang, style: style))
    }

    func sendStop() {
        sendControl(.stop)
    }

    func sendCancel() {
        sendControl(.cancel)
    }

    /// Streams a raw 16 kHz mono 16-bit signed LE PCM frame (<= 64 KB) to the paired desktop `agy` CLI.
    func sendAudio(_ pcm: Data) {
        guard !pcm.isEmpty, pcm.count <= 65_536, let task else { return }
        task.send(.data(pcm)) { [weak self] error in
            guard error != nil else { return }
            Task { @MainActor [weak self] in
                self?.onEvent?(.disconnected)
            }
        }
    }

    private func sendControl(_ message: AgyRelayMessage) {
        guard let task,
              let data = try? encoder.encode(message),
              let text = String(data: data, encoding: .utf8) else {
            return
        }
        task.send(.string(text)) { [weak self] error in
            guard error != nil else { return }
            Task { @MainActor [weak self] in
                self?.onEvent?(.disconnected)
            }
        }
    }

    private func receiveNext() {
        guard let task else { return }
        task.receive { [weak self] result in
            Task { @MainActor [weak self] in
                guard let self else { return }
                switch result {
                case .failure:
                    self.onEvent?(.disconnected)
                case .success(.string(let text)):
                    self.handleText(text)
                    self.receiveNext()
                case .success:
                    self.receiveNext()
                }
            }
        }
    }

    private func handleText(_ raw: String) {
        guard let data = raw.data(using: .utf8),
              let msg = try? decoder.decode(AgyRelayMessage.self, from: data) else {
            return
        }
        switch msg.type {
        case "status":
            if let status = msg.status {
                onEvent?(.status(status))
            }
        case "live":
            if let text = msg.text {
                onEvent?(.live(text))
            }
        case "final":
            if let text = msg.text {
                onEvent?(.final(text))
            }
        case "error":
            onEvent?(.error(code: msg.code ?? "relay_error", message: msg.message ?? "Relay error"))
        default:
            break
        }
    }
}
