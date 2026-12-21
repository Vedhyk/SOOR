import Combine
import Foundation

/// Main-actor observable bridge wrapping `AgyRelayClient` and `AgyRelaySettings`
/// for SwiftUI views in `HEXMobile` and keyboard extensions.
@MainActor
final class AgyRelayBridge: ObservableObject {
    @Published var relayBaseWssURL: String {
        didSet { settings.relayBaseWssURL = relayBaseWssURL }
    }

    @Published var accountID: String {
        didSet { settings.accountID = accountID }
    }

    @Published var token: String {
        didSet { settings.token = token }
    }

    @Published var selectedEngine: AgyRelayEngine {
        didSet {
            settings.selectedEngine = selectedEngine
            refreshEffectiveEngine()
        }
    }

    @Published private(set) var status: AgyRelayStatus = .desktopOffline
    @Published private(set) var isConnected: Bool = false
    @Published private(set) var liveText: String = ""
    @Published private(set) var finalText: String = ""
    @Published private(set) var lastError: String?
    @Published private(set) var effectiveEngine: AgyRelayEngine?

    var downloadedFallback: AgyRelayEngine? {
        didSet { refreshEffectiveEngine() }
    }

    var isPaired: Bool {
        settings.isPaired
    }

    private let client: AgyRelayClient
    private let settings: AgyRelaySettings

    init(
        settings: AgyRelaySettings = AgyRelaySettings(),
        client: AgyRelayClient = AgyRelayClient(),
        downloadedFallback: AgyRelayEngine? = nil
    ) {
        self.settings = settings
        self.client = client
        self.downloadedFallback = downloadedFallback
        self.relayBaseWssURL = settings.relayBaseWssURL
        self.accountID = settings.accountID
        self.token = settings.token
        self.selectedEngine = settings.selectedEngine

        if !settings.isPaired {
            self.status = .signInRequired
        }

        self.client.onEvent = { [weak self] event in
            Task { @MainActor [weak self] in
                self?.handle(event)
            }
        }

        refreshEffectiveEngine()
    }

    func connect() {
        lastError = nil
        guard settings.isPaired else {
            isConnected = false
            status = .signInRequired
            lastError = String(localized: "Enter a wss:// relay URL, account ID, and pairing token.", bundle: InterfaceLanguage.bundle)
            refreshEffectiveEngine()
            return
        }

        client.connect(
            baseWssURL: settings.relayBaseWssURL,
            accountID: settings.accountID,
            token: settings.token
        )
        isConnected = true
        refreshEffectiveEngine()
    }

    /// Applies a `soor://pair?...` or `wss://.../v1/relay?...` link, persists the
    /// credentials, and connects immediately. Returns `false` if the link is invalid.
    @discardableResult
    func applyPairingLink(_ raw: String) -> Bool {
        guard let pairing = AgyRelayPairingLink.parse(raw) else {
            lastError = String(localized: "That pairing link isn't valid. Scan the QR code again or check the link.", bundle: InterfaceLanguage.bundle)
            return false
        }
        applyPairing(pairing)
        return true
    }

    /// Applies a parsed `AgyRelayPairingLink`, persists the credentials, and connects.
    func applyPairing(_ pairing: AgyRelayPairingLink) {
        relayBaseWssURL = pairing.relayBaseWssURL
        accountID = pairing.accountID
        token = pairing.token
        lastError = nil
        connect()
    }

    /// Reloads credentials saved by an incoming `soor://pair` deep link.
    func reloadFromSettingsAndConnect() {
        relayBaseWssURL = settings.relayBaseWssURL
        accountID = settings.accountID
        token = settings.token
        if settings.isPaired {
            connect()
        } else {
            refreshEffectiveEngine()
        }
    }

    func disconnect() {
        client.disconnect()
        isConnected = false
        status = settings.isPaired ? .desktopOffline : .signInRequired
        refreshEffectiveEngine()
    }

    func clearPairing() {
        client.disconnect()
        settings.clearPairing()
        relayBaseWssURL = ""
        accountID = ""
        token = ""
        isConnected = false
        status = .signInRequired
        liveText = ""
        finalText = ""
        lastError = nil
        refreshEffectiveEngine()
    }

    func startDictation(lang: String = "km", style: String? = nil) {
        lastError = nil
        liveText = ""
        finalText = ""

        guard let resolved = resolveEffectiveEngine() else {
            lastError = String(localized: "Desktop is offline and no local fallback engine is available.", bundle: InterfaceLanguage.bundle)
            return
        }

        if resolved == .agyCli {
            status = .recording
            client.sendStart(lang: lang, style: style)
        } else {
            refreshEffectiveEngine()
        }
    }

    func sendPCMFrame(_ data: Data) {
        guard isConnected else { return }
        client.sendAudio(data)
    }

    func stopDictation() {
        guard isConnected else { return }
        status = .finishing
        client.sendStop()
    }

    func cancelDictation() {
        guard isConnected else { return }
        client.sendCancel()
        liveText = ""
        status = settings.isPaired ? .ready : .signInRequired
        refreshEffectiveEngine()
    }

    /// Resolves the active dictation engine using `AgyRelayRouting.effectiveEngine(...)`.
    /// When the selected engine is `agyCli` and the paired desktop is offline, this returns
    /// the downloaded fallback engine if one is configured.
    @discardableResult
    func resolveEffectiveEngine(fallback: AgyRelayEngine? = nil) -> AgyRelayEngine? {
        let resolved = AgyRelayRouting.effectiveEngine(
            selected: selectedEngine,
            relayStatus: status,
            downloadedFallback: fallback ?? downloadedFallback
        )
        effectiveEngine = resolved
        return resolved
    }

    private func refreshEffectiveEngine() {
        effectiveEngine = AgyRelayRouting.effectiveEngine(
            selected: selectedEngine,
            relayStatus: status,
            downloadedFallback: downloadedFallback
        )
    }

    private func handle(_ event: AgyRelayClient.Event) {
        switch event {
        case .status(let newStatus):
            status = newStatus
            isConnected = true
            refreshEffectiveEngine()
        case .live(let text):
            liveText = text
        case .final(let text):
            finalText = text
            liveText = text
            if status == .recording || status == .finishing {
                status = .ready
            }
            refreshEffectiveEngine()
        case .error(let code, let message):
            lastError = message.isEmpty ? code : message
            if code == "signin_required" || code == "unauthorized" {
                status = .signInRequired
            }
            refreshEffectiveEngine()
        case .disconnected:
            isConnected = false
            status = settings.isPaired ? .desktopOffline : .signInRequired
            refreshEffectiveEngine()
        }
    }
}
