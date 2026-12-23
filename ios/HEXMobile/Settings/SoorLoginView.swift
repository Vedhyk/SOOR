import AuthenticationServices
import SwiftUI
import UIKit

/// Official SOOR sign-in screen styled with Obsidian Ink & Angkor Gold tokens.
/// Users can pair their phone and computer in one step via QR code / pairing link
/// (no Google account or manual URLs required), or continue with Google when configured.
struct AccountIntroduction: View {
    @StateObject private var bridge = AgyRelayBridge()
    let proceed: () -> Void

    var body: some View {
        SoorLoginView(bridge: bridge, proceed: proceed)
    }
}

struct SoorLoginView: View {

    @ObservedObject var bridge: AgyRelayBridge
    var proceed: (() -> Void)? = nil
    @Environment(\.dismiss) private var dismiss

    @State private var isSigningIn = false
    @State private var statusMessage: String?
    @State private var errorMessage: String?
    @State private var showConnection = false
    @State private var showPairing = false
    @State private var showQRScanner = false
    @AppStorage("soor.agyRelay.appEnabled", store: KeyboardBridge.sharedDefaults)
    private var appEnabled = false
    @AppStorage("soor.agyRelay.keyboardEnabled", store: KeyboardBridge.sharedDefaults)
    private var keyboardEnabled = false
    @Environment(\.webAuthenticationSession) private var browser
    private var googleClientID: String {
        let configured = Bundle.main.object(forInfoDictionaryKey: "GIDClientID") as? String ?? ""
        return configured.isEmpty ? settings.googleClientID : configured
    }

    private var previewAccount: Bool {
        OnboardingFixture.isSnapshot && ProcessInfo.processInfo.arguments.contains("onboarding-account")
    }

    private let authClient = SoorGoogleAuthClient()
    private let settings = AgyRelaySettings()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 24) {
                    Spacer(minLength: 18)

                    soorMark
                        .frame(width: 72, height: 72)

                    VStack(spacing: 8) {
                        Text("You can use SOOR without a computer.")
                            .font(.soor(.title2, size: 22).weight(.semibold))
                            .foregroundStyle(HexTheme.accent)
                            .multilineTextAlignment(.center)
                        Text("Desktop pairing is optional")
                            .font(.soor(.subheadline, size: 15))
                            .foregroundStyle(HexTheme.textMuted)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 12)
                    }

                    if let proceed, (previewAccount || (!settings.isSignedIn && !bridge.isPaired)) {
                        Button(action: proceed) {
                            Text("Use this iPhone")
                                .font(.soor(.body, size: 17).weight(.semibold))
                                .foregroundStyle(HexTheme.obsidianInk)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 14)
                                .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .disabled(isSigningIn)

                        DisclosureGroup("Connect a computer", isExpanded: $showPairing) {
                            pairingPrimaryActions
                                .padding(.top, 10)
                        }
                        .font(.soor(.subheadline, size: 15).weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                        .tint(HexTheme.textMuted)
                        .padding(14)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
                        .overlay(
                            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                                .stroke(HexTheme.borderStrong.opacity(0.6), lineWidth: 1)
                        )
                    } else {
                        if settings.isSignedIn {
                            signedInCard
                        } else if bridge.isPaired {
                            pairedCard
                        } else {
                            pairingPrimaryActions
                        }

                        if let proceed {
                            Button(action: proceed) {
                                Text("Continue")
                            }
                            .disabled(isSigningIn)
                            .foregroundStyle(HexTheme.accent)
                            .frame(minHeight: 44)
                        }
                    }

                    if let statusMessage {
                        Text(statusMessage)
                            .font(.soor(.footnote, size: 13))
                            .foregroundStyle(HexTheme.accent)
                            .multilineTextAlignment(.center)
                    }

                    if let errorMessage {
                        Text(errorMessage)
                            .font(.soor(.footnote, size: 13))
                            .foregroundStyle(HexTheme.danger)
                            .multilineTextAlignment(.center)
                    }

                    DisclosureGroup("Connection", isExpanded: $showConnection) {
                        VStack(alignment: .leading, spacing: 10) {
                            TextField("Server address", text: $bridge.relayBaseWssURL)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .font(.footnote.monospaced())
                                .foregroundStyle(HexTheme.textBase)
                                .padding(10)
                                .background(HexTheme.bgDeep, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            TextField("Account", text: $bridge.accountID)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .font(.footnote.monospaced())
                                .foregroundStyle(HexTheme.textBase)
                                .padding(10)
                                .background(HexTheme.bgDeep, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            SecureField("Passcode", text: $bridge.token)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .font(.footnote.monospaced())
                                .foregroundStyle(HexTheme.textBase)
                                .padding(10)
                                .background(HexTheme.bgDeep, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            Button(bridge.isConnected ? String(localized: "Disconnect", bundle: InterfaceLanguage.bundle) : String(localized: "Connect", bundle: InterfaceLanguage.bundle)) {
                                if bridge.isConnected {
                                    bridge.disconnect()
                                } else {
                                    bridge.connect()
                                }
                            }
                            .font(.soor(.subheadline, size: 15).weight(.semibold))
                            .foregroundStyle(HexTheme.obsidianInk)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                            .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                        }
                        .padding(.top, 8)
                    }
                    .font(.soor(.footnote, size: 13).weight(.medium))
                    .foregroundStyle(HexTheme.textMuted)
                    .tint(HexTheme.textMuted)
                    .padding(14)
                    .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
                    .overlay(
                        RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                            .stroke(HexTheme.borderStrong.opacity(0.6), lineWidth: 1)
                    )

                    Spacer(minLength: 16)
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
            }
            .background(HexTheme.bgDeep.ignoresSafeArea())
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    if proceed != nil { InterfaceLanguageSwitch() }
                    else { Button("Done") { dismiss() }.foregroundStyle(HexTheme.accent) }
                }
            }
        }
        .sheet(isPresented: $showQRScanner) {
            SoorQRScannerView { scanned in
                handlePairingLink(scanned)
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .soorPairingLinkApplied)) { _ in
            bridge.reloadFromSettingsAndConnect()
            statusMessage = String(localized: "Paired with your computer.", bundle: InterfaceLanguage.bundle)
            errorMessage = nil
        }
    }

    private var soorMark: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .fill(HexTheme.bgBase)
                .overlay(
                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .stroke(HexTheme.angkorGold.opacity(0.35), lineWidth: 1)
                )
            HexMarkView(size: 40, color: HexTheme.accent, coreColor: HexTheme.soorBrass)
        }
    }

    private var pairingPrimaryActions: some View {
        VStack(spacing: 12) {
            Button {
                showQRScanner = true
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: "qrcode.viewfinder")
                        .font(.soor(.title3, size: 20))
                    Text("Scan pairing QR")
                        .font(.soor(.body, size: 17).weight(.semibold))
                }
                .foregroundStyle(HexTheme.obsidianInk)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 14)
                .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }

            Button {
                pastePairingLink()
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "link")
                        .font(.soor(.subheadline, size: 15).weight(.semibold))
                    Text("Paste pairing link")
                        .font(.soor(.subheadline, size: 15).weight(.semibold))
                }
                .foregroundStyle(HexTheme.textBase)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
                .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .stroke(HexTheme.borderStrong.opacity(0.8), lineWidth: 1)
                )
            }

            googleSignInButton
        }
    }

    private var pairedCard: some View {
        VStack(spacing: 14) {
            HStack(spacing: 12) {
                Circle()
                    .fill(HexTheme.ink800)
                    .frame(width: 42, height: 42)
                    .overlay(
                        Image(systemName: "laptopcomputer.and.iphone")
                            .font(.soor(.subheadline, size: 15).weight(.semibold))
                            .foregroundStyle(HexTheme.accent)
                    )
                VStack(alignment: .leading, spacing: 2) {
                    Text("Paired with desktop")
                        .font(.soor(.body, size: 17).weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Text(bridge.accountID)
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textMuted)
                }
                Spacer()
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(HexTheme.success)
            }

            Button("Disconnect & clear pairing") {
                bridge.clearPairing()
                statusMessage = String(localized: "Pairing removed.", bundle: InterfaceLanguage.bundle)
                errorMessage = nil
            }
            .font(.soor(.subheadline, size: 15).weight(.medium))
            .foregroundStyle(HexTheme.danger)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .background(HexTheme.dangerSurface, in: RoundedRectangle(cornerRadius: 10, style: .continuous))

            Divider()
                .overlay(HexTheme.borderWeak)

            relayRoutingControls
        }
        .padding(16)
        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.angkorGold.opacity(0.25), lineWidth: 1)
        )
    }

    private var googleSignInButton: some View {
        Button {
            Task { await startGoogleSignIn() }
        } label: {
            HStack(spacing: 10) {
                if isSigningIn {
                    ProgressView()
                        .tint(HexTheme.textBase)
                } else {
                    Image(systemName: "g.circle.fill")
                        .font(.soor(.title3, size: 20))
                }
                Text(isSigningIn ? String(localized: "Signing in...", bundle: InterfaceLanguage.bundle) : String(localized: "Continue with Google", bundle: InterfaceLanguage.bundle))
                    .font(.soor(.subheadline, size: 15).weight(.semibold))
            }
            .foregroundStyle(HexTheme.textBase)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(HexTheme.borderStrong.opacity(0.8), lineWidth: 1)
            )
        }
        .disabled(isSigningIn)
    }

    private var signedInCard: some View {
        VStack(spacing: 14) {
            HStack(spacing: 12) {
                Circle()
                    .fill(HexTheme.ink800)
                    .frame(width: 42, height: 42)
                    .overlay(
                        Text(String(settings.userEmail.prefix(1)).uppercased())
                            .font(.soor(.headline, size: 17))
                            .foregroundStyle(HexTheme.accent)
                    )
                VStack(alignment: .leading, spacing: 2) {
                    Text(settings.userName.isEmpty ? String(localized: "Google Account", bundle: InterfaceLanguage.bundle) : settings.userName)
                        .font(.soor(.body, size: 17).weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Text(settings.userEmail)
                        .font(.soor(.footnote, size: 13))
                        .foregroundStyle(HexTheme.textMuted)
                }
                Spacer()
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(HexTheme.success)
            }

            Button("Sign out") {
                bridge.clearPairing()
                statusMessage = String(localized: "Signed out.", bundle: InterfaceLanguage.bundle)
                errorMessage = nil
            }
            .font(.soor(.subheadline, size: 15).weight(.medium))
            .foregroundStyle(HexTheme.danger)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .background(HexTheme.dangerSurface, in: RoundedRectangle(cornerRadius: 10, style: .continuous))

            Divider()
                .overlay(HexTheme.borderWeak)

            relayRoutingControls
        }
        .padding(16)
        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.angkorGold.opacity(0.25), lineWidth: 1)
        )
    }

    private var relayRoutingControls: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(relayStatusSubtitle)
                    .font(.soor(.footnote, size: 13))
                    .foregroundStyle(HexTheme.textMuted)
                Spacer()
                relayStatusPill
            }

            Toggle("Send app recordings to my paired desktop", isOn: $appEnabled)
                .font(.soor(.subheadline, size: 14))
                .foregroundStyle(HexTheme.textBase)
                .tint(HexTheme.angkorGold)
                .disabled(!bridge.isPaired || bridge.selectedEngine != .agyCli)

            Toggle("Send keyboard recordings to my paired desktop", isOn: $keyboardEnabled)
                .font(.soor(.subheadline, size: 14))
                .foregroundStyle(HexTheme.textBase)
                .tint(HexTheme.angkorGold)
                .disabled(!bridge.isPaired || bridge.selectedEngine != .agyCli)

            Text("Sends audio to your computer via SOOR. Keyboard needs Full Access.")
                .font(.soor(.footnote, size: 12))
                .foregroundStyle(HexTheme.textMuted)
        }
    }

    private var relayStatusSubtitle: String {
        switch bridge.status {
        case .ready, .recording, .finishing: String(localized: "Desktop connected", bundle: InterfaceLanguage.bundle)
        case .desktopOffline: String(localized: "Desktop offline", bundle: InterfaceLanguage.bundle)
        case .signInRequired: String(localized: "Pair to connect your computer", bundle: InterfaceLanguage.bundle)
        }
    }

    private var relayStatusPill: some View {
        let color: Color = {
            switch bridge.status {
            case .ready, .recording, .finishing: HexTheme.success
            case .desktopOffline: HexTheme.textMuted
            case .signInRequired: HexTheme.angkorGold
            }
        }()
        let label: String = {
            switch bridge.status {
            case .ready: String(localized: "Ready", bundle: InterfaceLanguage.bundle)
            case .recording: String(localized: "Listening", bundle: InterfaceLanguage.bundle)
            case .finishing: String(localized: "Finishing", bundle: InterfaceLanguage.bundle)
            case .desktopOffline: String(localized: "Offline", bundle: InterfaceLanguage.bundle)
            case .signInRequired: String(localized: "Pair", bundle: InterfaceLanguage.bundle)
            }
        }()
        return HStack(spacing: 5) {
            Circle().fill(color).frame(width: 6, height: 6)
            Text(label)
                .font(.soor(.caption, size: 12).weight(.semibold))
                .foregroundStyle(color)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(color.opacity(0.14), in: Capsule())
    }

    private func pastePairingLink() {
        let raw = UIPasteboard.general.string ?? ""
        guard !raw.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            statusMessage = nil
            errorMessage = String(localized: "Copy a pairing link first, then tap Paste pairing link.", bundle: InterfaceLanguage.bundle)
            return
        }
        handlePairingLink(raw)
    }

    private func handlePairingLink(_ raw: String) {
        if bridge.applyPairingLink(raw) {
            errorMessage = nil
            statusMessage = String(localized: "Paired with your computer.", bundle: InterfaceLanguage.bundle)
        } else {
            statusMessage = nil
            errorMessage = bridge.lastError ?? String(localized: "That pairing link isn't valid.", bundle: InterfaceLanguage.bundle)
        }
    }

    private func startGoogleSignIn() async {
        isSigningIn = true
        statusMessage = nil
        errorMessage = nil
        defer { isSigningIn = false }

        do {
            let config = try await authClient.fetchConfig()
            guard config.googleEnabled else {
                errorMessage = SoorAuthError.notConfigured.errorDescription
                return
            }
            let resolvedClientID = googleClientID.isEmpty
                ? (config.googleIosClientId ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                : googleClientID
            if resolvedClientID.isEmpty {
                errorMessage = String(localized: "Add the Google OAuth iOS Client ID to finish sign-in setup.", bundle: InterfaceLanguage.bundle)
                return
            }
            statusMessage = String(localized: "Opening Google sign-in...", bundle: InterfaceLanguage.bundle)
            let token = try await GoogleOAuth.idToken(clientID: resolvedClientID, browser: browser)
            statusMessage = nil
            await completeSignIn(idToken: token)
        } catch {
            statusMessage = nil
            errorMessage = error.localizedDescription
        }
    }

    func completeSignIn(idToken: String) async {
        isSigningIn = true
        errorMessage = nil
        defer { isSigningIn = false }

        do {
            let session = try await authClient.exchangeGoogleIdToken(idToken)
            settings.relayBaseWssURL = AgyRelaySettings.defaultRelayWssURL
            settings.accountID = session.account
            settings.token = session.token
            settings.userEmail = session.email
            settings.userName = session.name ?? ""

            bridge.relayBaseWssURL = AgyRelaySettings.defaultRelayWssURL
            bridge.accountID = session.account
            bridge.token = session.token
            bridge.connect()
            statusMessage = String(localized: "Signed in as \(session.email)", bundle: InterfaceLanguage.bundle)
        } catch {
            statusMessage = nil
            errorMessage = error.localizedDescription
        }
    }
}
