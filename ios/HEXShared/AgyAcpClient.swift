import Foundation

/// Errors emitted by `AgyAcpClient` when talking to `agy-acp-bridge.mjs`.
/// Surfaces empty replies explicitly so transient upstream issues never fail silently.
enum AgyAcpError: LocalizedError, Equatable, Sendable {
    case invalidURL
    case unauthorized
    case disconnected
    case emptyReply
    case serverError(code: Int, message: String)
    case invalidResponse

    var errorDescription: String? {
        switch self {
        case .invalidURL:
            "Invalid ACP bridge URL."
        case .unauthorized:
            "Unauthorized ACP token (HTTP 401)."
        case .disconnected:
            "ACP WebSocket disconnected."
        case .emptyReply:
            "Agent returned an empty response. Please retry."
        case let .serverError(_, message):
            message
        case .invalidResponse:
            "Invalid ACP JSON-RPC response."
        }
    }
}

struct AgyAcpPromptResult: Equatable, Sendable {
    let text: String
    let stopReason: String
}

/// Zero-dependency Swift 6 client for SOOR's standalone `agy acp` bridge
/// (`POST /v1/rpc` and `GET /v1/ws`). No paired personal computer required
/// when pointed at an always-on cloud `agy-acp-bridge.mjs` host.
actor AgyAcpClient {
    private let baseURL: URL
    private let token: String
    private let session: URLSession
    private var webSocketTask: URLSessionWebSocketTask?
    private var nextId = 1

    init(baseURL: URL, token: String, session: URLSession = .shared) {
        self.baseURL = baseURL
        self.token = token
        self.session = session
    }

    func healthCheck() async throws -> Bool {
        let url = baseURL.appending(path: "health")
        let (data, response) = try await session.data(from: url)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            return false
        }
        let json = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        return json?["ok"] as? Bool == true
    }

    func rpc(method: String, params: [String: Any] = [:]) async throws -> [String: Any] {
        let url = baseURL.appending(path: "v1/rpc")
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        let id = nextId
        nextId += 1
        let payload: [String: Any] = [
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        ]
        request.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let (data, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw AgyAcpError.invalidResponse
        }
        if http.statusCode == 401 {
            throw AgyAcpError.unauthorized
        }
        guard let json = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw AgyAcpError.invalidResponse
        }
        if let err = json["error"] as? [String: Any] {
            let code = err["code"] as? Int ?? -32000
            let message = err["message"] as? String ?? "ACP error"
            throw AgyAcpError.serverError(code: code, message: message)
        }
        guard let result = json["result"] as? [String: Any] else {
            throw AgyAcpError.invalidResponse
        }
        return result
    }

    func connectWebSocket() throws {
        guard var components = URLComponents(url: baseURL, resolvingAgainstBaseURL: false) else {
            throw AgyAcpError.invalidURL
        }
        components.scheme = (components.scheme == "https") ? "wss" : "ws"
        components.path = (components.path.hasSuffix("/") ? components.path : components.path + "/") + "v1/ws"
        components.queryItems = [URLQueryItem(name: "token", value: token)]
        guard let wsURL = components.url else {
            throw AgyAcpError.invalidURL
        }
        let task = session.webSocketTask(with: wsURL)
        self.webSocketTask = task
        task.resume()
    }

    func disconnectWebSocket() {
        webSocketTask?.cancel(with: .normalClosure, reason: nil)
        webSocketTask = nil
    }

    /// Sends a single streaming `session/prompt` over WebSocket and invokes `onChunk`
    /// as `agent_message_chunk` events arrive. Throws `AgyAcpError.emptyReply` if the
    /// turn finishes with empty text so the UI never fails silently.
    func sendPromptStreaming(
        sessionId: String,
        text: String,
        onChunk: (@Sendable (String) -> Void)? = nil
    ) async throws -> AgyAcpPromptResult {
        guard let task = webSocketTask else {
            throw AgyAcpError.disconnected
        }
        let id = nextId
        nextId += 1
        let payload: [String: Any] = [
            "jsonrpc": "2.0",
            "id": id,
            "method": "session/prompt",
            "params": [
                "sessionId": sessionId,
                "prompt": [["type": "text", "text": text]],
            ],
        ]
        let raw = try JSONSerialization.data(withJSONObject: payload)
        guard let encoded = String(data: raw, encoding: .utf8) else {
            throw AgyAcpError.invalidResponse
        }
        try await task.send(.string(encoded))

        var collected = ""
        while true {
            let message = try await task.receive()
            let jsonString: String
            switch message {
            case let .string(str):
                jsonString = str
            case let .data(data):
                jsonString = String(data: data, encoding: .utf8) ?? ""
            @unknown default:
                continue
            }
            guard let data = jsonString.data(using: .utf8),
                  let json = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                continue
            }
            if let method = json["method"] as? String, method == "session/update",
               let params = json["params"] as? [String: Any],
               let update = params["update"] as? [String: Any],
               let content = update["content"] as? [String: Any],
               let chunk = content["text"] as? String, !chunk.isEmpty {
                collected += chunk
                onChunk?(chunk)
                continue
            }
            if let replyId = json["id"] as? Int, replyId == id {
                if let err = json["error"] as? [String: Any] {
                    let code = err["code"] as? Int ?? -32000
                    let msg = err["message"] as? String ?? "ACP error"
                    throw AgyAcpError.serverError(code: code, message: msg)
                }
                let result = json["result"] as? [String: Any] ?? [:]
                let stopReason = result["stopReason"] as? String ?? "unknown"
                let trimmed = collected.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed.isEmpty {
                    throw AgyAcpError.emptyReply
                }
                return AgyAcpPromptResult(text: collected, stopReason: stopReason)
            }
        }
    }
}
