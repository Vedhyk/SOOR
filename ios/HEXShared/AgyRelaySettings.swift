import Foundation

/// Persists SOOR AGY Relay pairing credentials and preferred dictation engine
/// inside the shared App Group (`group.anomaly.hex.mobile`) when available so both
/// `HEXMobile` and `HEXKeyboard` read the same configuration.
final class AgyRelaySettings {
    static let appGroupID = "group.anomaly.hex.mobile"

    private enum Keys {
        static let relayBaseWssURL = "soor.agyRelay.baseWssURL"
        static let accountID = "soor.agyRelay.accountID"
        static let token = "soor.agyRelay.token"
        static let selectedEngine = "soor.agyRelay.selectedEngine"
        static let userEmail = "soor.agyRelay.userEmail"
        static let userName = "soor.agyRelay.userName"
        static let googleClientID = "soor.agyRelay.googleClientID"
    }

    static let defaultRelayWssURL = "wss://soor-agy-relay.soor-kh.workers.dev"
    static let defaultRelayHttpsURL = "https://soor-agy-relay.soor-kh.workers.dev"

    private let defaults: UserDefaults

    init(defaults: UserDefaults? = nil) {
        if let defaults {
            self.defaults = defaults
        } else if let shared = UserDefaults(suiteName: Self.appGroupID) {
            self.defaults = shared
        } else {
            self.defaults = .standard
        }
    }

    var relayBaseWssURL: String {
        get { defaults.string(forKey: Keys.relayBaseWssURL) ?? "" }
        set {
            let value = newValue.trimmingCharacters(in: .whitespacesAndNewlines)
            if value != relayBaseWssURL {
                appRelayEnabled = false
                keyboardRelayEnabled = false
            }
            defaults.set(value, forKey: Keys.relayBaseWssURL)
        }
    }

    var accountID: String {
        get { defaults.string(forKey: Keys.accountID) ?? "" }
        set {
            let value = newValue.trimmingCharacters(in: .whitespacesAndNewlines)
            if value != accountID {
                appRelayEnabled = false
                keyboardRelayEnabled = false
            }
            defaults.set(value, forKey: Keys.accountID)
        }
    }

    var token: String {
        get { defaults.string(forKey: Keys.token) ?? "" }
        set {
            let value = newValue.trimmingCharacters(in: .whitespacesAndNewlines)
            if value != token {
                appRelayEnabled = false
                keyboardRelayEnabled = false
            }
            defaults.set(value, forKey: Keys.token)
        }
    }

    var userEmail: String {
        get { defaults.string(forKey: Keys.userEmail) ?? "" }
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.userEmail) }
    }

    var userName: String {
        get { defaults.string(forKey: Keys.userName) ?? "" }
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.userName) }
    }

    var googleClientID: String {
        get { defaults.string(forKey: Keys.googleClientID) ?? "" }
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.googleClientID) }
    }

    var isSignedIn: Bool {
        !userEmail.isEmpty && isPaired
    }

    var appRelayEnabled: Bool {
        get { defaults.bool(forKey: "soor.agyRelay.appEnabled") }
        set { defaults.set(newValue, forKey: "soor.agyRelay.appEnabled") }
    }

    static let smartBase = "https://smart-test-soor-agy-relay.soor-kh.workers.dev"
    static let smartEndpoint = URL(string: smartBase + "/v1/transcribe")!
    static let cloudEndpoint = URL(string: defaultRelayHttpsURL + "/v1/transcribe")!
    static let smartInviteKey = "soor.smart.invite"
    static func validInviteDraft(_ code: String) -> Bool {
        code.utf8.count <= 16 && code.utf8.allSatisfy { byte in
            (48...57).contains(byte) || (65...70).contains(byte) || (97...102).contains(byte)
        }
    }

    static func validInvite(_ code: String) -> Bool {
        code.utf8.count == 16 && validInviteDraft(code)
    }

    var smartInvite: String {
        get {
            guard let code = defaults.string(forKey: Self.smartInviteKey) else { return "" }
            guard Self.validInvite(code) else {
                defaults.removeObject(forKey: Self.smartInviteKey)
                return ""
            }
            return code
        }
        set {
            if Self.validInvite(newValue) {
                defaults.set(newValue, forKey: Self.smartInviteKey)
            } else {
                defaults.removeObject(forKey: Self.smartInviteKey)
            }
        }
    }
    static let smartAppKey = "soor.smart.appEnabled"
    static let smartKeyboardKey = "soor.smart.keyboardEnabled"

    func recordingURL(keyboard: Bool, fullAccess: Bool = false) -> URL? {
        if selectedEngine == .cloudflareWhisper {
            return (!keyboard || fullAccess) ? Self.cloudEndpoint : nil
        }
        if selectedEngine == .geminiSmart {
            let consent = defaults.bool(forKey: keyboard ? Self.smartKeyboardKey : Self.smartAppKey)
            return consent && (!keyboard || fullAccess) ? Self.smartEndpoint : nil
        }
        guard selectedEngine == .agyCli, isPaired,
              keyboard ? (keyboardRelayEnabled && fullAccess) : appRelayEnabled,
              let url = AgyRelayRouting.relayURL(baseWssURL: relayBaseWssURL, accountID: accountID, token: token),
              url.scheme == "wss", url.host != nil else { return nil }
        return url
    }

    var keyboardRelayEnabled: Bool {
        get { defaults.bool(forKey: "soor.agyRelay.keyboardEnabled") }
        set { defaults.set(newValue, forKey: "soor.agyRelay.keyboardEnabled") }
    }

    var selectedEngine: AgyRelayEngine {
        get {
            guard let raw = defaults.string(forKey: Keys.selectedEngine),
                  let engine = AgyRelayEngine(rawValue: raw) else {
                return .cloudflareWhisper
            }
            return engine
        }
        set {
            defaults.set(newValue.rawValue, forKey: Keys.selectedEngine)
        }
    }

    /// Returns `true` when a secure relay URL (`wss://`), account ID, and pairing token are all set.
    var isPaired: Bool {
        let url = relayBaseWssURL.trimmingCharacters(in: .whitespacesAndNewlines)
        let account = accountID.trimmingCharacters(in: .whitespacesAndNewlines)
        let pairingToken = token.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !url.isEmpty, !account.isEmpty, !pairingToken.isEmpty else {
            return false
        }
        return url.lowercased().hasPrefix("wss://")
    }

    /// Removes stored relay pairing credentials and Google account info while keeping engine choice intact.
    func clearPairing() {
        appRelayEnabled = false
        keyboardRelayEnabled = false
        defaults.removeObject(forKey: Keys.relayBaseWssURL)
        defaults.removeObject(forKey: Keys.accountID)
        defaults.removeObject(forKey: Keys.token)
        defaults.removeObject(forKey: Keys.userEmail)
        defaults.removeObject(forKey: Keys.userName)
    }
}
