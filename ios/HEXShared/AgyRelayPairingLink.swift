import Foundation

/// Parsed relay pairing credentials extracted from a `soor://pair?...` deep link
/// or a direct `wss://.../v1/relay?account=...&token=...` URL.
struct AgyRelayPairingLink: Equatable, Sendable {
    let relayBaseWssURL: String
    let accountID: String
    let token: String

    /// Parses a pairing URL string (trimmed) into validated relay credentials.
    static func parse(_ raw: String) -> AgyRelayPairingLink? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let url = URL(string: trimmed) else {
            return nil
        }
        return parse(url)
    }

    /// Parses a `soor://pair?...` deep link or `wss://.../v1/relay?...` URL into
    /// validated relay credentials. Returns `nil` for unrelated or invalid URLs.
    static func parse(_ url: URL) -> AgyRelayPairingLink? {
        guard let components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return nil
        }

        let scheme = (components.scheme ?? "").lowercased()
        let host = (components.host ?? "").lowercased()
        let path = components.path.lowercased()
        let items = components.queryItems ?? []

        func queryValue(_ names: String...) -> String? {
            for name in names {
                if let value = items.first(where: { $0.name.lowercased() == name })?.value {
                    let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !trimmed.isEmpty { return trimmed }
                }
            }
            return nil
        }

        let baseWssURL: String
        if scheme == "soor" && (host == "pair" || path == "/pair") {
            let candidate = queryValue("server", "relay", "url") ?? AgyRelaySettings.defaultRelayWssURL
            guard let normalized = normalizeWssBaseURL(candidate) else { return nil }
            baseWssURL = normalized
        } else if scheme == "wss" && path.hasSuffix("/v1/relay") {
            guard let normalized = normalizeWssBaseURL(url.absoluteString) else { return nil }
            baseWssURL = normalized
        } else {
            return nil
        }

        guard let account = queryValue("account", "accountid"),
              isValidAccountID(account),
              let token = queryValue("token", "passcode"),
              token.count >= 16 else {
            return nil
        }

        return AgyRelayPairingLink(
            relayBaseWssURL: baseWssURL,
            accountID: account,
            token: token
        )
    }

    /// Canonical `soor://pair` link for QR codes and sharing.
    func asDeepLink() -> URL? {
        var components = URLComponents()
        components.scheme = "soor"
        components.host = "pair"
        components.queryItems = [
            URLQueryItem(name: "server", value: relayBaseWssURL),
            URLQueryItem(name: "account", value: accountID),
            URLQueryItem(name: "token", value: token),
        ]
        return components.url
    }

    private static func normalizeWssBaseURL(_ raw: String) -> String? {
        guard var parts = URLComponents(string: raw.trimmingCharacters(in: .whitespacesAndNewlines)),
              parts.scheme?.lowercased() == "wss",
              let host = parts.host, !host.isEmpty else {
            return nil
        }
        parts.scheme = "wss"
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        return parts.url?.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    }

    private static func isValidAccountID(_ value: String) -> Bool {
        guard (8...64).contains(value.count) else { return false }
        return value.unicodeScalars.allSatisfy { scalar in
            let v = scalar.value
            return (0x30...0x39).contains(v) // 0-9
                || (0x41...0x5A).contains(v) // A-Z
                || (0x61...0x7A).contains(v) // a-z
                || v == 0x5F                 // _
                || v == 0x2D                 // -
        }
    }
}

extension Notification.Name {
    static let soorPairingLinkApplied = Notification.Name("soor.agyRelay.pairingLinkApplied")
}
