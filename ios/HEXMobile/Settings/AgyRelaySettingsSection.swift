import SwiftUI

/// Clean, zero-jargon dictation connection card styled with `HexTheme` tokens.
/// Hides engine plumbing (relay URLs, account IDs, tokens) inside an optional
/// `Advanced` disclosure group so regular users only see plain SOOR status.
struct AgyRelaySettingsSection: View {
    @ObservedObject var bridge: AgyRelayBridge
    @State private var showAdvanced = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("SOOR voice")
                        .font(.body.weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                    Text(statusSubtitle)
                        .font(.footnote)
                        .foregroundStyle(HexTheme.textMuted)
                }
                Spacer()
                statusPill
            }

            Divider()
                .overlay(HexTheme.borderWeak)

            Menu {
                ForEach(DictationEngine.allCases) { engine in
                    Button {
                        bridge.settings.selectedEngine = engine
                        bridge.resolveEffectiveEngine(fallback: nil)
                    } label: {
                        if bridge.settings.selectedEngine == engine {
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
                    Text(friendlyName(for: bridge.settings.selectedEngine))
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

            if bridge.status == .signInRequired {
                Text("Sign in to SOOR on your computer to continue.")
                    .font(.footnote)
                    .foregroundStyle(HexTheme.danger)
            }

            DisclosureGroup("Connection", isExpanded: $showAdvanced) {
                VStack(alignment: .leading, spacing: 10) {
                    TextField("Server address", text: $bridge.settings.relayBaseWssURL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    TextField("Account", text: $bridge.settings.accountID)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    SecureField("Passcode", text: $bridge.settings.token)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.footnote.monospaced())
                        .foregroundStyle(HexTheme.textBase)
                        .padding(10)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))

                    HStack(spacing: 8) {
                        Button(bridge.isConnected ? "Disconnect" : "Connect") {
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
        .padding(16)
        .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.borderWeak, lineWidth: 1)
        )
    }

    private func friendlyName(for engine: DictationEngine) -> String {
        switch engine {
        case .agyCli: "Automatic"
        case .localKhmerOnnx: "Khmer offline"
        case .localWhisper: "Multilingual offline"
        case .localParakeet: "English offline"
        case .cloudflareWhisper: "Cloud"
        }
    }

    private var statusSubtitle: String {
        switch bridge.status {
        case .ready, .recording, .finishing: "Ready in every app"
        case .desktopOffline: "Uses offline model when away"
        case .signInRequired: "Sign in needed on your computer"
        }
    }

    private var statusPill: some View {
        let color: Color = {
            switch bridge.status {
            case .ready, .recording, .finishing: HexTheme.success
            case .desktopOffline: HexTheme.textMuted
            case .signInRequired: HexTheme.danger
            }
        }()
        let label: String = {
            switch bridge.status {
            case .ready: "Ready"
            case .recording: "Listening"
            case .finishing: "Finishing"
            case .desktopOffline: "Offline"
            case .signInRequired: "Sign in"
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
