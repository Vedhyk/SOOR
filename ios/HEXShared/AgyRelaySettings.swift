import Foundation

/// Persists SOOR AGY Relay pairing credentials and preferred dictation engine
/// inside the shared App Group (`group.ly.anoma.hex`) when available so both
/// `HEXMobile` and `HEXKeyboard` read the same configuration.
final class AgyRelaySettings {
    static let appGroupID = "group.ly.anoma.hex"

    private enum Keys {
        static let relayBaseWssURL = "soor.agyRelay.baseWssURL"
        static let accountID = "soor.agyRelay.accountID"
        static let token = "soor.agyRelay.token"
        static let selectedEngine = "soor.agyRelay.selectedEngine"
    }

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
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.relayBaseWssURL) }
    }

    var accountID: String {
        get { defaults.string(forKey: Keys.accountID) ?? "" }
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.accountID) }
    }

    var token: String {
        get { defaults.string(forKey: Keys.token) ?? "" }
        set { defaults.set(newValue.trimmingCharacters(in: .whitespacesAndNewlines), forKey: Keys.token) }
    }

    var selectedEngine: DictationEngine {
        get {
            guard let raw = defaults.string(forKey: Keys.selectedEngine),
                  let engine = DictationEngine(rawValue: raw) else {
                return .agyCli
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

    /// Removes stored relay pairing credentials while keeping the user's selected engine intact.
    func clearPairing() {
        defaults.removeObject(forKey: Keys.relayBaseWssURL)
        defaults.removeObject(forKey: Keys.accountID)
        defaults.removeObject(forKey: Keys.token)
    }
}
