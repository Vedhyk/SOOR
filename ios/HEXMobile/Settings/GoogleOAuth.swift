import AuthenticationServices
import CryptoKit
import Foundation
import SwiftUI

/// Installed-app authorization. No client secret is embedded in the app.
enum GoogleOAuth {
    private static func base64URL(_ data: Data) -> String {
        data.base64EncodedString().replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    private static func randomValue() -> String {
        var generator = SystemRandomNumberGenerator()
        return base64URL(Data((0..<32).map { _ in UInt8.random(in: .min ... .max, using: &generator) }))
    }

    @MainActor
    static func idToken(clientID: String, browser: WebAuthenticationSession) async throws -> String {
        guard clientID.hasSuffix(".apps.googleusercontent.com") else { throw SoorAuthError.notConfigured }
        let scheme = clientID.split(separator: ".").reversed().joined(separator: ".")
        let redirect = scheme + ":/oauth2redirect"
        let verifier = randomValue()
        let state = randomValue()
        let challenge = base64URL(Data(SHA256.hash(data: Data(verifier.utf8))))
        var auth = URLComponents(string: "https://accounts.google.com/o/oauth2/v2/auth")!
        auth.queryItems = [
            "client_id": clientID, "redirect_uri": redirect, "response_type": "code",
            "scope": "openid email profile", "state": state,
            "code_challenge": challenge, "code_challenge_method": "S256"
        ].map { URLQueryItem(name: $0.key, value: $0.value) }
        guard let url = auth.url else { throw SoorAuthError.invalidEndpoint }
        let response = try await browser.authenticate(using: url, callbackURLScheme: scheme)
        let params = URLComponents(url: response, resolvingAgainstBaseURL: false)?.queryItems ?? []
        guard response.scheme == scheme, response.host == nil, response.path == "/oauth2redirect",
              params.first(where: { $0.name == "state" })?.value == state,
              let code = params.first(where: { $0.name == "code" })?.value, !code.isEmpty else {
            throw SoorAuthError.invalidToken
        }
        var body = URLComponents()
        body.queryItems = [
            "grant_type": "authorization_code", "client_id": clientID, "code": code,
            "redirect_uri": redirect, "code_verifier": verifier
        ].map { URLQueryItem(name: $0.key, value: $0.value) }
        var request = URLRequest(url: URL(string: "https://oauth2.googleapis.com/token")!)
        request.httpMethod = "POST"
        request.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        request.httpBody = body.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B").data(using: .utf8)
        let (data, result) = try await URLSession.shared.data(for: request)
        struct Tokens: Decodable { let id_token: String }
        guard (result as? HTTPURLResponse)?.statusCode == 200,
              let tokens = try? JSONDecoder().decode(Tokens.self, from: data),
              !tokens.id_token.isEmpty else { throw SoorAuthError.invalidToken }
        return tokens.id_token
    }
}
