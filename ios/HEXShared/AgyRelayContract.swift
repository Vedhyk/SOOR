import Foundation

/// Selectable voice dictation engines for SOOR Mobile (iOS app + keyboard extension).
/// `agyCli` is the default engine, routed to the user's paired desktop SOOR bridge
/// via the Cloudflare Worker + Durable Object WebSocket relay (`site/agy-relay-worker.ts`).
/// Downloadable local models stay selectable and act as offline fallbacks.
enum AgyRelayEngine: String, CaseIterable, Codable, Identifiable {
    case geminiSmart = "gemini-smart"
    case agyCli = "agy-cli"
    case localKhmerOnnx = "local-khmer-onnx"
    case localWhisper = "local-whisper"
    case localParakeet = "local-parakeet"
    case cloudflareWhisper = "cf-whisper"

    static let `default`: AgyRelayEngine = .cloudflareWhisper

    var id: String { rawValue }

    var displayName: String {
        switch self {
        case .geminiSmart: "Gemini SMART (Labs)"
        case .agyCli: "SOOR Signature (AGY CLI)"
        case .localKhmerOnnx: "Khmer Offline (Sota-ASR 26M)"
        case .localWhisper: "Whisper Multilingual"
        case .localParakeet: "Parakeet Fast English"
        case .cloudflareWhisper: "SOOR Cloud Whisper"
        }
    }
}

/// Connection state reported by the Cloudflare Worker AGY relay.
enum AgyRelayStatus: String, Codable {
    case ready
    case desktopOffline = "desktop_offline"
    case signInRequired = "signin_required"
    case recording
    case finishing
}

/// Control messages exchanged with `site/src/agy-relay-protocol.ts`.
struct AgyRelayMessage: Codable, Equatable {
    let type: String
    var lang: String?
    var style: String?
    var status: AgyRelayStatus?
    var engine: String?
    var text: String?
    var code: String?
    var message: String?

    static func start(lang: String = "km", style: String? = nil) -> AgyRelayMessage {
        AgyRelayMessage(type: "start", lang: lang, style: style)
    }

    static let stop = AgyRelayMessage(type: "stop")
    static let cancel = AgyRelayMessage(type: "cancel")
    static let ping = AgyRelayMessage(type: "ping")
}

enum AgyRelayRouting {
    /// Picks the effective engine for a dictation attempt without stalling.
    /// Uses `agyCli` when the paired desktop is ready; otherwise uses the user's
    /// downloaded local fallback if available.
    static func effectiveEngine(
        selected: AgyRelayEngine,
        relayStatus: AgyRelayStatus,
        downloadedFallback: AgyRelayEngine?
    ) -> AgyRelayEngine? {
        guard selected == .agyCli else { return selected }
        if relayStatus == .ready || relayStatus == .recording {
            return .agyCli
        }
        return downloadedFallback
    }

    /// Builds the relay WebSocket URL for a paired iPhone (no Tailscale required).
    static func relayURL(baseWssURL: String, accountID: String, token: String) -> URL? {
        var trimmed = baseWssURL
        while trimmed.hasSuffix("/") { trimmed.removeLast() }
        var components = URLComponents(string: "\(trimmed)/v1/relay")
        components?.queryItems = [
            URLQueryItem(name: "role", value: "mobile"),
            URLQueryItem(name: "account", value: accountID),
            URLQueryItem(name: "token", value: token),
        ]
        return components?.url
    }
}
