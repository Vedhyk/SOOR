import SwiftUI

/// Clean, zero-jargon dictation connection card styled with `HexTheme` tokens.
/// Shows a one-tap "Sign in with Google" entry (opening `SoorLoginView`) and
/// hides manual connection fields inside a collapsed disclosure group.
struct AgyRelaySettingsSection: View {
    @ObservedObject var bridge: AgyRelayBridge
    @State private var showLoginSheet = false
    @State private var showAdvanced = false

    private let settings = AgyRelaySettings()
    @AppStorage("soor.agyRelay.appEnabled", store: KeyboardBridge.sharedDefaults)
    private var appEnabled = false
    @AppStorage("soor.agyRelay.keyboardEnabled", store: KeyboardBridge.sharedDefaults)
    private var keyboardEnabled = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Paired desktop")
                        .font(.body.weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Text(statusSubtitle)
                        .font(.footnote)
                        .foregroundStyle(HexTheme.textMuted)
                }
                Spacer()
                statusPill
            }

            Button {
                showLoginSheet = true
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: settings.isSignedIn ? "person.crop.circle.fill" : (bridge.isPaired ? "laptopcomputer.and.iphone" : "qrcode.viewfinder"))
                        .font(.body)
                    Text(primaryButtonTitle)
                        .font(.subheadline.weight(.semibold))
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                }
                .foregroundStyle((settings.isSignedIn || bridge.isPaired) ? HexTheme.textBase : HexTheme.obsidianInk)
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(
                    (settings.isSignedIn || bridge.isPaired) ? HexTheme.layer01 : HexTheme.angkorGold,
                    in: RoundedRectangle(cornerRadius: HexTheme.controlRadius)
                )
            }

            Divider()
                .overlay(HexTheme.borderWeak)

            Toggle("Send app recordings to my paired desktop", isOn: $appEnabled)
            .disabled(!bridge.isPaired || bridge.selectedEngine != .agyCli)

            Toggle("Send keyboard recordings to my paired desktop", isOn: $keyboardEnabled)
            .disabled(!bridge.isPaired || bridge.selectedEngine != .agyCli)

            Text("Enabled recordings travel through the SOOR relay after you stop. Keyboard dictation also requires Full Access. Leave both off for on-device speech.")
                .font(.footnote)
                .foregroundStyle(HexTheme.textMuted)

            Menu {
                ForEach(AgyRelayEngine.allCases) { engine in
                    Button {
                        bridge.selectedEngine = engine
                        bridge.resolveEffectiveEngine(fallback: nil)
                    } label: {
                        if bridge.selectedEngine == engine {
                            Label(friendlyName(for: engine), systemImage: "checkmark")
                        } else {
                            Text(friendlyName(for: engine))
                        }
                    }
                }
            } label: {
                HStack {
                    Text("Voice mode")
                        .font(.subheadline)
                        .foregroundStyle(HexTheme.textMuted)
                    Spacer()
                    Text(friendlyName(for: bridge.selectedEngine))
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Image(systemName: "chevron.up.chevron.down")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(HexTheme.textMuted)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                .overlay(
                    RoundedRectangle(cornerRadius: HexTheme.controlRadius)
                        .stroke(HexTheme.borderWeak, lineWidth: 1)
                )
            }

            if bridge.status == .signInRequired && !settings.isSignedIn && !bridge.isPaired {
                Text("Scan a pairing QR code or paste a pairing link to connect your computer.")
                    .font(.footnote)
                    .foregroundStyle(HexTheme.textMuted)
            }

            DisclosureGroup("Connection", isExpanded: $showAdvanced) {
                VStack(alignment: .leading, spacing: 10) {
                    TextField("Server address", text: $bridge.relayBaseWssURL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    TextField("Account", text: $bridge.accountID)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    SecureField("Passcode", text: $bridge.token)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    HStack(spacing: 8) {
                        Button(bridge.isConnected ? String(localized: "Disconnect", bundle: InterfaceLanguage.bundle) : String(localized: "Connect", bundle: InterfaceLanguage.bundle)) {
                            if bridge.isConnected {
                                bridge.disconnect()
                            } else {
                                bridge.connect()
                            }
                        }
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(bridge.isConnected ? HexTheme.textBase : HexTheme.textContrast)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .background(
                            bridge.isConnected ? HexTheme.layer02 : HexTheme.bgContrast,
                            in: RoundedRectangle(cornerRadius: HexTheme.controlRadius)
                        )

                        Button("Clear") {
                            bridge.clearPairing()
                        }
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(HexTheme.danger)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 9)
                        .background(HexTheme.dangerSurface, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                    }
                }
                .padding(.top, 8)
            }
            .font(.footnote.weight(.medium))
            .foregroundStyle(HexTheme.textMuted)
            .tint(HexTheme.textMuted)
        }
        .tint(HexTheme.angkorGold)
        .padding(16)
        .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.borderWeak, lineWidth: 1)
        )
        .onAppear {
            if bridge.isPaired && !bridge.isConnected && !ProcessInfo.processInfo.arguments.contains("--snap-state") {
                bridge.connect()
            }
        }
        .sheet(isPresented: $showLoginSheet) {
            SoorLoginView(bridge: bridge)
        }
        .onReceive(NotificationCenter.default.publisher(for: .soorPairingLinkApplied)) { _ in
            bridge.reloadFromSettingsAndConnect()
        }
    }

    private var primaryButtonTitle: String {
        if bridge.isPaired && ProcessInfo.processInfo.arguments.contains("--snap-state") {
            return String(localized: "Manage pairing", bundle: InterfaceLanguage.bundle)
        }
        if settings.isSignedIn {
            return settings.userEmail
        }
        if bridge.isPaired {
            return String(localized: "Paired: \(bridge.accountID)", bundle: InterfaceLanguage.bundle)
        }
        return String(localized: "Pair with QR or link", bundle: InterfaceLanguage.bundle)
    }

    private func friendlyName(for engine: AgyRelayEngine) -> String {
        switch engine {
        case .agyCli: String(localized: "SOOR Signature", bundle: InterfaceLanguage.bundle)
        case .localKhmerOnnx: String(localized: "Khmer offline", bundle: InterfaceLanguage.bundle)
        case .localWhisper: String(localized: "Multilingual offline", bundle: InterfaceLanguage.bundle)
        case .localParakeet: String(localized: "English offline", bundle: InterfaceLanguage.bundle)
        case .cloudflareWhisper: String(localized: "Cloud", bundle: InterfaceLanguage.bundle)
        }
    }

    private var statusSubtitle: String {
        switch bridge.status {
        case .ready, .recording, .finishing: String(localized: "Desktop connected", bundle: InterfaceLanguage.bundle)
        case .desktopOffline: String(localized: "Desktop offline", bundle: InterfaceLanguage.bundle)
        case .signInRequired: String(localized: "Pair to connect your computer", bundle: InterfaceLanguage.bundle)
        }
    }

    private var statusPill: some View {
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
                .font(.caption.weight(.semibold))
                .foregroundStyle(color)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(color.opacity(0.14), in: Capsule())
    }
}
