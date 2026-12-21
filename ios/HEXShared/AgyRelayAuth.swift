import Foundation

/// Response returned by `POST /v1/auth/google` on the SOOR relay worker.
struct SoorGoogleAuthSession: Decodable, Equatable {
    let ok: Bool
    let account: String
    let token: String
    let email: String
    let name: String?
    let picture: String?
    let desktopUrl: String
    let mobileUrl: String
}

/// Response returned by `GET /v1/auth/config` on the SOOR relay worker.
struct SoorAuthConfig: Decodable, Equatable {
    let ok: Bool
    let googleEnabled: Bool
    let googleIosClientId: String?
    let relayWssUrl: String
}

enum SoorAuthError: LocalizedError {
    case invalidEndpoint
    case notConfigured
    case invalidToken
    case serverError(String)

    var errorDescription: String? {
        switch self {
        case .invalidEndpoint:
            return String(localized: "Unable to reach SOOR sign-in service.", bundle: InterfaceLanguage.bundle)
        case .notConfigured:
            return String(localized: "Google sign-in is being finished. Please try again soon.", bundle: InterfaceLanguage.bundle)
        case .invalidToken:
            return String(localized: "Google sign-in could not be verified. Please try again.", bundle: InterfaceLanguage.bundle)
        case .serverError(let message):
            return message
        }
    }
}

/// Exchanges a Google ID token for deterministic SOOR relay room credentials
/// shared across the user's computer and mobile devices.
final class SoorGoogleAuthClient: Sendable {
    private let session: URLSession

    init(session: URLSession = .shared) {
        self.session = session
    }

    func fetchConfig(baseHttpsURL: String = AgyRelaySettings.defaultRelayHttpsURL) async throws -> SoorAuthConfig {
        guard let url = URL(string: "\(trimmed(baseHttpsURL))/v1/auth/config") else {
            throw SoorAuthError.invalidEndpoint
        }
        let (data, response) = try await session.data(from: url)
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw SoorAuthError.serverError("Could not load sign-in status.")
        }
        return try JSONDecoder().decode(SoorAuthConfig.self, from: data)
    }

    func exchangeGoogleIdToken(
        _ idToken: String,
        baseHttpsURL: String = AgyRelaySettings.defaultRelayHttpsURL
    ) async throws -> SoorGoogleAuthSession {
        guard let url = URL(string: "\(trimmed(baseHttpsURL))/v1/auth/google") else {
            throw SoorAuthError.invalidEndpoint
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(["idToken": idToken])

        let (data, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw SoorAuthError.invalidEndpoint
        }

        switch http.statusCode {
        case 200...299:
            return try JSONDecoder().decode(SoorGoogleAuthSession.self, from: data)
        case 401:
            throw SoorAuthError.invalidToken
        case 503:
            throw SoorAuthError.notConfigured
        default:
            let message = (try? JSONDecoder().decode(ServerErrorBody.self, from: data).error)
                ?? String(localized: "Sign-in failed. Please try again.", bundle: InterfaceLanguage.bundle)
            throw SoorAuthError.serverError(message)
        }
    }

    private func trimmed(_ raw: String) -> String {
        raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    }

    private struct ServerErrorBody: Decodable {
        let error: String
    }
}
