import SwiftUI

/// Settings section for configuring SOOR's desktop AGY Relay pairing and
/// default dictation engine, styled strictly with `HexTheme` tokens.
struct AgyRelaySettingsSection: View {
    @ObservedObject var bridge: AgyRelayBridge

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            headerRow
            enginePickerRow

            if let fallbackNotice = fallbackStatusText {
                Text(fallbackNotice)
                    .font(.caption)
                    .foregroundStyle(HexTheme.textMuted)
            }

            Divider()
                .background(HexTheme.borderWeak)

            pairingFields

            if let error = bridge.lastError, !error.isEmpty {
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.caption)
                        .foregroundStyle(HexTheme.danger)
                    Text(error)
                        .font(.caption)
                        .foregroundStyle(HexTheme.danger)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                        .fill(HexTheme.dangerSurface)
                )
            }

            actionButtons
        }
        .padding(16)
        .background(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius, style: .continuous)
                .fill(HexTheme.layer01)
                .overlay(
                    RoundedRectangle(cornerRadius: HexTheme.cardRadius, style: .continuous)
                        .strokeBorder(HexTheme.borderWeak, lineWidth: 1)
                )
        )
    }

    private var headerRow: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text("SOOR Relay")
                    .font(.headline)
                    .foregroundStyle(HexTheme.textBase)
                Text("Route dictation to your paired desktop bridge.")
                    .font(.caption)
                    .foregroundStyle(HexTheme.textMuted)
            }

            Spacer(minLength: 8)

            statusPill
        }
    }

    private var statusPill: some View {
        let info = statusPresentation
        return HStack(spacing: 6) {
            HexStatusDot(color: info.color, size: 7)
            Text(info.label)
                .font(.caption.weight(.medium))
                .foregroundStyle(info.color)
                .lineLimit(1)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(
            Capsule()
                .fill(info.color.opacity(0.14))
                .overlay(
                    Capsule()
                        .strokeBorder(info.color.opacity(0.28), lineWidth: 1)
                )
        )
        .accessibilityElement(children: .combine)
        .accessibilityLabel("SOOR Relay status: \(info.label)")
    }

    private var enginePickerRow: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Dictation Engine")
                .font(.subheadline.weight(.medium))
                .foregroundStyle(HexTheme.textBase)

            Menu {
                ForEach(DictationEngine.allCases) { engine in
                    Button {
                        bridge.selectedEngine = engine
                    } label: {
                        if bridge.selectedEngine == engine {
                            Label(engine.displayName, systemImage: "checkmark")
                        } else {
                            Text(engine.displayName)
                        }
                    }
                }
            } label: {
                HStack(spacing: 8) {
                    Text(bridge.selectedEngine.displayName)
                        .font(.subheadline)
                        .foregroundStyle(HexTheme.textBase)
                        .lineLimit(1)
                    Spacer()
                    Image(systemName: "chevron.up.chevron.down")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(HexTheme.textMuted)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(
                    RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                        .fill(HexTheme.bgBase)
                        .overlay(
                            RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                .strokeBorder(HexTheme.borderWeak, lineWidth: 1)
                        )
                )
            }
            .accessibilityLabel("Dictation engine")
            .accessibilityValue(bridge.selectedEngine.displayName)
        }
    }

    private var pairingFields: some View {
        VStack(alignment: .leading, spacing: 10) {
            labeledField(title: "Relay URL") {
                TextField("wss://relay.example.com", text: $bridge.relayBaseWssURL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .font(.subheadline)
                    .foregroundStyle(HexTheme.textBase)
            }

            labeledField(title: "Account ID") {
                TextField("soor-account-id", text: $bridge.accountID)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.subheadline)
                    .foregroundStyle(HexTheme.textBase)
            }

            labeledField(title: "Pairing Token") {
                SecureField("Token", text: $bridge.token)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.subheadline)
                    .foregroundStyle(HexTheme.textBase)
            }
        }
    }

    private func labeledField<Content: View>(
        title: String,
        @ViewBuilder content: () -> Content
    ) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(title)
                .font(.caption.weight(.medium))
                .foregroundStyle(HexTheme.textMuted)

            content()
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(
                    RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                        .fill(HexTheme.bgBase)
                        .overlay(
                            RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                .strokeBorder(HexTheme.borderWeak, lineWidth: 1)
                        )
                )
        }
    }

    private var actionButtons: some View {
        HStack(spacing: 10) {
            if bridge.isConnected {
                Button {
                    bridge.disconnect()
                } label: {
                    Text("Disconnect")
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(HexTheme.textBase)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(
                            RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                .fill(HexTheme.bgBase)
                                .overlay(
                                    RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                        .strokeBorder(HexTheme.borderWeak, lineWidth: 1)
                                )
                        )
                }
                .buttonStyle(.plain)
            } else {
                Button {
                    bridge.connect()
                } label: {
                    Text("Connect")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(HexTheme.bgBase)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(
                            RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                .fill(bridge.isPaired ? HexTheme.success : HexTheme.textMuted)
                        )
                }
                .buttonStyle(.plain)
                .disabled(!bridge.isPaired)
            }

            Button {
                bridge.clearPairing()
            } label: {
                Text("Clear Pairing")
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(HexTheme.danger)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 10)
                    .background(
                        RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                            .fill(HexTheme.bgBase)
                            .overlay(
                                RoundedRectangle(cornerRadius: HexTheme.controlRadius, style: .continuous)
                                    .strokeBorder(HexTheme.borderWeak, lineWidth: 1)
                            )
                    )
            }
            .buttonStyle(.plain)
        }
    }

    private var statusPresentation: (label: String, color: Color) {
        switch bridge.status {
        case .ready:
            return ("Ready", HexTheme.success)
        case .recording:
            return ("Recording", HexTheme.success)
        case .finishing:
            return ("Finishing", HexTheme.textMuted)
        case .desktopOffline:
            return ("Desktop offline", HexTheme.textMuted)
        case .signInRequired:
            return ("Sign in required", HexTheme.danger)
        }
    }

    private var fallbackStatusText: String? {
        guard bridge.selectedEngine == .agyCli,
              bridge.status != .ready,
              bridge.status != .recording else {
            return nil
        }
        if let effective = bridge.effectiveEngine, effective != .agyCli {
            return "Using fallback engine: \(effective.displayName)."
        }
        return "Desktop is offline. Download a local engine to use as a fallback."
    }
}
