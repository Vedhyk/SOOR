import AuthenticationServices
import SwiftUI

/// Official SOOR sign-in screen styled with Obsidian Ink & Angkor Gold tokens.
/// Users tap "Continue with Google" to pair their phone and computer automatically
/// with zero manual URLs or passcodes.
struct SoorLoginView: View {
    @ObservedObject var bridge: AgyRelayBridge
    @Environment(\.dismiss) private var dismiss

    @State private var isSigningIn = false
    @State private var statusMessage: String?
    @State private var errorMessage: String?
    @State private var showConnection = false
    @Environment(\.webAuthenticationSession) private var browser
    private var googleClientID: String {
        let configured = Bundle.main.object(forInfoDictionaryKey: "GIDClientID") as? String ?? ""
        return configured.isEmpty ? settings.googleClientID : configured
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
                        Text("Sign in to SOOR")
                            .font(.title2.weight(.semibold))
                            .foregroundStyle(HexTheme.goldHighlight)
                        Text("Use the same Google account on your phone and computer to sync voice typing automatically.")
                            .font(.subheadline)
                            .foregroundStyle(HexTheme.textMuted)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 12)
                    }

                    if settings.isSignedIn {
                        signedInCard
                    } else {
                        googleSignInButton
                    }

                    if let statusMessage {
                        Text(statusMessage)
                            .font(.footnote)
                            .foregroundStyle(HexTheme.angkorGold)
                            .multilineTextAlignment(.center)
                    }

                    if let errorMessage {
                        Text(errorMessage)
                            .font(.footnote)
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
                                .background(HexTheme.obsidianInk, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            TextField("Account", text: $bridge.accountID)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .font(.footnote.monospaced())
                                .foregroundStyle(HexTheme.textBase)
                                .padding(10)
                                .background(HexTheme.obsidianInk, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            SecureField("Passcode", text: $bridge.token)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .font(.footnote.monospaced())
                                .foregroundStyle(HexTheme.textBase)
                                .padding(10)
                                .background(HexTheme.obsidianInk, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                            Button(bridge.isConnected ? "Disconnect" : "Connect") {
                                if bridge.isConnected {
                                    bridge.disconnect()
                                } else {
                                    bridge.connect()
                                }
                            }
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(HexTheme.obsidianInk)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                            .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                        }
                        .padding(.top, 8)
                    }
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(HexTheme.textMuted)
                    .tint(HexTheme.textMuted)
                    .padding(14)
                    .background(HexTheme.ink900, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
                    .overlay(
                        RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                            .stroke(HexTheme.ink700.opacity(0.6), lineWidth: 1)
                    )

                    Spacer(minLength: 16)
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
            }
            .background(HexTheme.obsidianInk.ignoresSafeArea())
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
                        .foregroundStyle(HexTheme.angkorGold)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    private var soorMark: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .fill(HexTheme.ink900)
                .overlay(
                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .stroke(HexTheme.angkorGold.opacity(0.35), lineWidth: 1)
                )
            HStack(alignment: .center, spacing: 4) {
                RoundedRectangle(cornerRadius: 2).fill(HexTheme.soorBrass).frame(width: 4, height: 14)
                RoundedRectangle(cornerRadius: 2).fill(HexTheme.angkorGold).frame(width: 4, height: 24)
                RoundedRectangle(cornerRadius: 2).fill(HexTheme.goldHighlight).frame(width: 5, height: 34)
                RoundedRectangle(cornerRadius: 2).fill(HexTheme.angkorGold).frame(width: 4, height: 24)
                RoundedRectangle(cornerRadius: 2).fill(HexTheme.soorBrass).frame(width: 4, height: 14)
            }
        }
    }

    private var googleSignInButton: some View {
        Button {
            Task { await startGoogleSignIn() }
        } label: {
            HStack(spacing: 10) {
                if isSigningIn {
                    ProgressView()
                        .tint(HexTheme.obsidianInk)
                } else {
                    Image(systemName: "g.circle.fill")
                        .font(.title3)
                }
                Text(isSigningIn ? "Signing in..." : "Continue with Google")
                    .font(.body.weight(.semibold))
            }
            .foregroundStyle(HexTheme.obsidianInk)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
            .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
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
                            .font(.headline)
                            .foregroundStyle(HexTheme.angkorGold)
                    )
                VStack(alignment: .leading, spacing: 2) {
                    Text(settings.userName.isEmpty ? "Google Account" : settings.userName)
                        .font(.body.weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Text(settings.userEmail)
                        .font(.footnote)
                        .foregroundStyle(HexTheme.textMuted)
                }
                Spacer()
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(HexTheme.success)
            }

            Button("Sign out") {
                bridge.clearPairing()
                statusMessage = "Signed out."
                errorMessage = nil
            }
            .font(.subheadline.weight(.medium))
            .foregroundStyle(HexTheme.danger)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .background(HexTheme.dangerSurface, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
        .padding(16)
        .background(HexTheme.ink900, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.angkorGold.opacity(0.25), lineWidth: 1)
        )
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
                errorMessage = "Add the Google OAuth iOS Client ID to finish sign-in setup."
                return
            }
            statusMessage = "Opening Google sign-in..."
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
            statusMessage = "Signed in as \(session.email)"
        } catch {
            statusMessage = nil
            errorMessage = error.localizedDescription
        }
    }
}
