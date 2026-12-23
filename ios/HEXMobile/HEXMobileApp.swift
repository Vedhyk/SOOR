import SwiftUI
import UIKit

@main
struct HEXMobileApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @AppStorage(InterfaceLanguage.key, store: KeyboardBridge.sharedDefaults)
    private var interfaceLanguage = InterfaceLanguage.khmer
    @AppStorage(SoorAppearance.key, store: KeyboardBridge.sharedDefaults)
    private var appearance = SoorAppearance.system
    @State private var dictation = DictationController.shared
    @State private var openedFromKeyboard = Self.initialOpenedFromKeyboard
    @State private var showSetup = SettingsSnapshotFixture.showsSetupSheet
    @State private var openPage: SettingsPage?
    /// Counts the keyboard's Open Hex taps from the Hex key menu: each one shows Home.
    @State private var homeRequests = 0

    init() {
        TypingLogSettings().turnOffOnce()
        #if DEBUG
        #if targetEnvironment(simulator)
        if ProcessInfo.processInfo.arguments.contains("--repair-legacy-settings-preview"),
           let defaults = KeyboardBridge.sharedDefaults {
            SettingsSnapshotFixture.repairLegacyPreview(in: defaults)
        }
        #endif
        FullKeyboardSettings().applyLaunchArguments()
        TypingLogSettings().applyLaunchArguments()
        HinglishSettings().applyLaunchArguments()
        GreeklishSettings().applyLaunchArguments()
        TwoLanguageDictationSettings().applyLaunchArguments()
        ShowWhatGoesInSettings().applyLaunchArguments()
        ParakeetLiveWordsSettings().applyLaunchArguments()
        VoiceIsolationSettings().applyLaunchArguments()
        WhileDictatingAudioSettings().applyLaunchArguments()
        MultilingualParakeetSettings().applyLaunchArguments()
        KeyboardParakeetSettings().applyLaunchArguments()
        SettingsSnapshotFixture.applyDefaults()
        #endif
        KeyboardParakeetSettings().forgetUnavailableWithoutReason()
        HexInbox.sweep()
    }

    private enum BridgeAction: Equatable {
        case copy(String)
        case dictate
    }

    private static func parseBridgeURL(_ url: URL) -> BridgeAction? {
        guard let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
              (components.scheme ?? "").lowercased() == "soor",
              ((components.host ?? "").lowercased() == "bridge"
                || components.path.lowercased() == "/bridge") else {
            return nil
        }
        let items = components.queryItems ?? []
        let action = items.first(where: { $0.name.lowercased() == "action" })?.value?.lowercased()
        if let rawText = items.first(where: { $0.name.lowercased() == "text" })?.value,
           !rawText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            let cleaned = rawText.replacingOccurrences(
                of: "([ក-៓])[ \\t]+([។៕ៗ])",
                with: "$1$2",
                options: .regularExpression
            )
            return .copy(cleaned)
        }
        if action == "dictate" {
            return .dictate
        }
        return nil
    }

    private static var initialOpenedFromKeyboard: Bool {
        #if DEBUG
        let args = ProcessInfo.processInfo.arguments
        guard let idx = args.firstIndex(of: "--snap-state"), idx + 1 < args.count else {
            return false
        }
        return args[idx + 1].hasPrefix("handoff-")
        #else
        return false
        #endif
    }

    #if DEBUG
    @ViewBuilder
    private var debugSnapshotView: some View {
        if let keyboardScene = KeyboardSnapshotStage.requestedScene {
            KeyboardSnapshotStage(scene: keyboardScene)
        } else if let fullKeyboardScene = FullKeyboardSnapshotStage.requestedScene {
            FullKeyboardSnapshotStage(scene: fullKeyboardScene)
        } else if let experimentsScene = ExperimentsSnapshotStage.requestedScene {
            ExperimentsSnapshotStage(scene: experimentsScene)
        } else if let hostedScene = HostedKeyboardConversationStage.requestedScene {
            HostedKeyboardConversationStage(scene: hostedScene, dictation: dictation)
        }
    }

    private static var hasDebugSnapshotScene: Bool {
        KeyboardSnapshotStage.requestedScene != nil
            || FullKeyboardSnapshotStage.requestedScene != nil
            || ExperimentsSnapshotStage.requestedScene != nil
            || HostedKeyboardConversationStage.requestedScene != nil
    }
    #endif

    var body: some Scene {
        WindowGroup {
            Group {
                if ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil {
                    Color.clear
                } else {
                    #if DEBUG
                    if Self.hasDebugSnapshotScene {
                        debugSnapshotView
                    } else {
                        mainWindowContent
                    }
                    #else
                    mainWindowContent
                    #endif
                }
            }
            .preferredColorScheme(appearance.scheme)
            .environment(\.locale, interfaceLanguage.locale)
            .font(.soor(.body, size: 17))
            .lineSpacing(interfaceLanguage == .khmer ? 3 : 0)
        }
    }

    @ViewBuilder
    private var mainWindowContent: some View {
        #if HEX_RESEARCH
        TypingLabView()
        #else
        ContentView(
            dictation: dictation,
            openedFromKeyboard: $openedFromKeyboard,
            showSetup: $showSetup,
            openPage: $openPage,
            homeRequests: homeRequests
        )
        .onOpenURL { url in
            // What's new waits for an open that no link asked for.
            WhatsNew.openedByLink = true
            // A Hex words file from AirDrop, Files or Open in Hex: its review sheet.
            if HexInbox.open(url) { return }
            // A `soor://pair?...` pairing link from QR code or desktop app.
            if let pairing = AgyRelayPairingLink.parse(url) {
                let relaySettings = AgyRelaySettings()
                relaySettings.relayBaseWssURL = pairing.relayBaseWssURL
                relaySettings.accountID = pairing.accountID
                relaySettings.token = pairing.token
                NotificationCenter.default.post(name: .soorPairingLinkApplied, object: nil)
                openPage = .dictation
                return
            }
            // A `soor://bridge?...` handoff from Safari or iOS Shortcuts.
            // Keeps SOOR UI completely free of external names or links.
            if let bridgeAction = Self.parseBridgeURL(url) {
                openedFromKeyboard = false
                showSetup = false
                openPage = nil
                switch bridgeAction {
                case .copy(let cleanedText):
                    UIPasteboard.general.string = cleanedText
                    homeRequests += 1
                case .dictate:
                    homeRequests += 1
                }
                return
            }
            guard let request = KeyboardLaunchRequest(url: url) else { return }
            if case .setup = request {
                openedFromKeyboard = false
                showSetup = true
            } else if case .translationSettings = request {
                openedFromKeyboard = false
                openPage = .dictation
            } else if case .home = request {
                openedFromKeyboard = false
                showSetup = false
                homeRequests += 1
            } else if case .pasteSettings = request {
                openedFromKeyboard = false
                openPage = .keyboard
                if let settingsURL = URL(string: UIApplication.openSettingsURLString) {
                    UIApplication.shared.open(settingsURL)
                }
            } else {
                openedFromKeyboard = true
            }
            dictation.handleKeyboardLaunch(request)
        }
        .onChange(of: scenePhase, initial: true) { _, phase in
            if phase == .background {
                // The next open counts as plain again unless a link comes with it.
                WhatsNew.openedByLink = false
                openedFromKeyboard = false
                dictation.appMovedToBackground()
            } else if phase == .active {
                dictation.endStaleLiveActivities()
                dictation.appBecameActive()
                // Settings › Dictation › Speech model in keyboard: picks its download up.
                dictation.startKeyboardParakeetDownloadIfWanted()
                // Settings › Labs › Smart context autocorrect: downloads its model on Wi-Fi.
                TypingLMDownload.shared.startAutomaticallyIfNeeded()
                // Settings › Labs › 14-language speech model: downloads on Wi-Fi when opted in.
                CohereNanoDownload.shared.startAutomaticallyIfNeeded()
            }
        }
        #endif
    }
}
