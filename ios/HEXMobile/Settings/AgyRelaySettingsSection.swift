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

    @State private var smartInvite = ""
    @State private var rejectedInvite = false
    @AppStorage(AgyRelaySettings.smartAppKey, store: KeyboardBridge.sharedDefaults)
    private var smartApp = false
    @AppStorage(AgyRelaySettings.smartKeyboardKey, store: KeyboardBridge.sharedDefaults)
    private var smartKeyboard = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if bridge.selectedEngine == .cloudflareWhisper {
                cloudSettings
            } else if bridge.selectedEngine == .geminiSmart {
                SecureField("SMART test invite code", text: Binding(
                    get: { smartInvite },
                    set: { input in
                        let draft = input.trimmingCharacters(in: .whitespacesAndNewlines)
                        rejectedInvite = !AgyRelaySettings.validInviteDraft(draft)
                        smartInvite = rejectedInvite ? "" : draft
                        settings.smartInvite = smartInvite
                    }
                ))
                    .onAppear { smartInvite = settings.smartInvite }
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .padding(10)
                    .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                Text("Use a SOOR invite, never an API key.")
                    .font(.soorBody(.footnote, size: 13))
                    .foregroundStyle(rejectedInvite ? HexTheme.danger : HexTheme.textMuted)
                Toggle("Use Gemini SMART in the app", isOn: $smartApp)
                Toggle("Use Gemini SMART in the keyboard", isOn: $smartKeyboard)
                Text("SOOR sends audio to Google. Keyboard needs Full Access.")
                    .font(.soorBody(.footnote, size: 13))
                    .foregroundStyle(HexTheme.textMuted)
            } else {
                desktopSettings
            }

            voiceMenu

            if bridge.selectedEngine != .geminiSmart && bridge.selectedEngine != .cloudflareWhisper {
                connectionSettings
            }
        }
        .tint(HexTheme.angkorGold)
        .padding(16)
        .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.cardRadius)
                .stroke(HexTheme.borderWeak, lineWidth: 1)
        )
        .onAppear {
            if bridge.selectedEngine == .agyCli && bridge.isPaired && !bridge.isConnected && !ProcessInfo.processInfo.arguments.contains("--snap-state") {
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

    @ViewBuilder
    private var desktopSettings: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text("Paired desktop")
                    .font(.soor(.body, size: 17).weight(.medium))
                    .foregroundStyle(HexTheme.textBase)
                Text(statusSubtitle)
                    .font(.soorBody(.footnote, size: 13))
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
                    .font(.soor(.subheadline, size: 15).weight(.semibold))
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

        Text("Sends audio to your computer via SOOR. Keyboard needs Full Access.")
            .font(.soorBody(.footnote, size: 13))
            .foregroundStyle(HexTheme.textMuted)

        signatureStatusNotice
    }

    @ViewBuilder
    private var cloudSettings: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text("SOOR Cloud")
                    .font(.soor(.body, size: 17).weight(.medium))
                    .foregroundStyle(HexTheme.textBase)
                Text("Khmer and English without a computer")
                    .font(.soorBody(.footnote, size: 13))
                    .foregroundStyle(HexTheme.textMuted)
            }
            Spacer()
            HStack(spacing: 5) {
                Circle().fill(HexTheme.success).frame(width: 6, height: 6)
                Text("Ready")
                    .font(.soor(.caption, size: 12).weight(.semibold))
                    .foregroundStyle(HexTheme.success)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(HexTheme.success.opacity(0.14), in: Capsule())
        }
        Text("Sends audio to SOOR. Keyboard needs Full Access.")
            .font(.soorBody(.footnote, size: 13))
            .foregroundStyle(HexTheme.textMuted)
    }

    @ViewBuilder
    private var signatureStatusNotice: some View {
        if bridge.selectedEngine == .agyCli {
            if !bridge.isPaired {
                noticeBox(
                    icon: "cloud",
                    text: "No desktop paired yet. Switch to Cloud for instant Khmer and English dictation without a computer.",
                    actionTitle: "Switch to Cloud",
                    action: {
                        bridge.selectedEngine = .cloudflareWhisper
                        bridge.resolveEffectiveEngine(fallback: nil)
                    }
                )
            } else if !appEnabled && !keyboardEnabled {
                noticeBox(
                    icon: "exclamationmark.circle",
                    text: "SOOR Signature is off right now. Turn on app or keyboard recording, or switch to Cloud without a computer.",
                    actionTitle: "Turn on both",
                    action: {
                        appEnabled = true
                        keyboardEnabled = true
                        if !bridge.isConnected {
                            bridge.connect()
                        }
                    },
                    secondaryTitle: "Switch to Cloud",
                    secondaryAction: {
                        bridge.selectedEngine = .cloudflareWhisper
                        bridge.resolveEffectiveEngine(fallback: nil)
                    }
                )
            } else if bridge.status == .desktopOffline {
                noticeBox(
                    icon: "wifi.slash",
                    text: "Paired desktop is offline. Reconnect your desktop or switch to Cloud to dictate right away.",
                    actionTitle: "Switch to Cloud",
                    action: {
                        bridge.selectedEngine = .cloudflareWhisper
                        bridge.resolveEffectiveEngine(fallback: nil)
                    },
                    secondaryTitle: "Reconnect",
                    secondaryAction: {
                        bridge.connect()
                    }
                )
            }
        }
    }

    private func noticeBox(
        icon: String,
        text: LocalizedStringKey,
        actionTitle: LocalizedStringKey?,
        action: (() -> Void)?,
        secondaryTitle: LocalizedStringKey? = nil,
        secondaryAction: (() -> Void)? = nil
    ) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: icon)
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(HexTheme.angkorGold)
                    .padding(.top, 2)
                Text(text)
                    .font(.soorBody(.footnote, size: 13))
                    .foregroundStyle(HexTheme.textBase)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let actionTitle, let action {
                Button(action: action) {
                    Text(actionTitle)
                        .font(.soorBody(.footnote, size: 13).weight(.semibold))
                        .foregroundStyle(HexTheme.obsidianInk)
                        .frame(maxWidth: .infinity, minHeight: 36)
                        .background(HexTheme.angkorGold, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                }
                .buttonStyle(.plain)
            }
            if let secondaryTitle, let secondaryAction {
                Button(action: secondaryAction) {
                    Text(secondaryTitle)
                        .font(.soorBody(.footnote, size: 13).weight(.semibold))
                        .foregroundStyle(HexTheme.textBase)
                        .frame(maxWidth: .infinity, minHeight: 36)
                        .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                        .overlay(
                            RoundedRectangle(cornerRadius: HexTheme.controlRadius)
                                .stroke(HexTheme.borderWeak, lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
        .overlay(
            RoundedRectangle(cornerRadius: HexTheme.controlRadius)
                .stroke(HexTheme.borderWeak, lineWidth: 1)
        )
    }

    private var voiceMenu: some View {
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
                    .font(.soor(.subheadline, size: 15))
                    .foregroundStyle(HexTheme.textMuted)
                Spacer()
                Text(friendlyName(for: bridge.selectedEngine))
                    .font(.soor(.subheadline, size: 15).weight(.medium))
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
    }

    @ViewBuilder
    private var connectionSettings: some View {
        if bridge.status == .signInRequired && !settings.isSignedIn && !bridge.isPaired {
            Text("Scan a pairing QR code or paste a pairing link to connect your computer.")
                .font(.soorBody(.footnote, size: 13))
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
                    .font(.soor(.subheadline, size: 15).weight(.semibold))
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
                    .font(.soor(.subheadline, size: 15).weight(.semibold))
                    .foregroundStyle(HexTheme.danger)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(HexTheme.dangerSurface, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                }
            }
            .padding(.top, 8)
        }
        .font(.soorBody(.footnote, size: 13).weight(.medium))
        .foregroundStyle(HexTheme.textMuted)
        .tint(HexTheme.textMuted)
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
        case .geminiSmart: engine.displayName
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
                .font(.soor(.caption, size: 12).weight(.semibold))
                .foregroundStyle(color)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(color.opacity(0.14), in: Capsule())
    }
}

/// A separate, user-driven handoff. Does not connect the relay or start an audio session.
struct MobileVoiceEntry: View {
    @State private var showing = false

    var body: some View {
        Button { showing = true } label: {
            SettingsLinkLabel(title: String(localized: "Voice draft", bundle: InterfaceLanguage.bundle), icon: "square.and.pencil")
        }
        .buttonStyle(.plain)
        .sheet(isPresented: $showing) { MobileVoiceEditor() }
    }
}

private struct MobileVoiceEditor: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @State private var draft = ""
    @State private var previous: String?
    @State private var copied = false
    @State private var empty = false
    @State private var discard = false
    @FocusState private var editing: Bool

    private var cleaned: String {
        draft.replacingOccurrences(of: "([ក-៓])[ \\t]+([។៕ៗ])", with: "$1$2", options: .regularExpression)
    }

    private func replace(_ value: String) {
        previous = draft
        draft = value
        copied = false
        empty = false
    }

    private func launch() {
        editing = false
        guard let url = URL(string: "antigravity://open?prompt=") else { return }
        openURL(url) { opened in
            if !opened, let web = URL(string: "https://antigravity.google.com/remote") {
                openURL(web)
            }
        }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    VStack(alignment: .leading, spacing: 12) {
                        Label("Dictate on this phone", systemImage: "waveform")
                            .font(.soor(.headline, size: 17).weight(.semibold))
                        Text("Paste a draft to edit it or fix Khmer punctuation.")
                            .font(.soor(.subheadline, size: 15))
                        Button(action: launch) {
                            Label("Open voice draft", systemImage: "arrow.up.right")
                                .fontWeight(.semibold)
                                .frame(maxWidth: .infinity, minHeight: 48)
                                .foregroundStyle(.black)
                                .background(HexTheme.angkorGold, in: Capsule())
                        }
                    }
                    .padding()
                    .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Button {
                                guard let text = UIPasteboard.general.string,
                                      !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
                                    empty = true
                                    return
                                }
                                replace(draft.isEmpty ? text : draft + "\n" + text)
                            } label: {
                                if draft.isEmpty { Text("Paste text") } else { Text("Append text") }
                            }
                            Spacer()
                            if let previous {
                                Button("Undo") {
                                    draft = previous
                                    self.previous = nil
                                    copied = false
                                    empty = false
                                }
                            }
                        }
                        if empty { Text("Copy your draft text first.").font(.soorBody(.footnote, size: 13)) }
                        TextField("Edit your draft", text: Binding(get: { draft }, set: {
                            draft = $0
                            previous = nil
                            copied = false
                            empty = false
                        }), axis: .vertical)
                        .font(.soorBody(.body, size: 18))
                        .lineSpacing(5)
                        .lineLimit(4...10)
                        .focused($editing)
                        .padding(12)
                        .background(HexTheme.bgBase, in: RoundedRectangle(cornerRadius: HexTheme.controlRadius))
                        if cleaned != draft {
                            Button("Fix Khmer punctuation") { replace(cleaned) }
                        }
                        if !draft.isEmpty {
                            HStack {
                                Button {
                                    UIPasteboard.general.string = draft
                                    copied = true
                                } label: {
                                    if copied { Text("Copied") } else { Text("Copy") }
                                }
                                Spacer()
                                ShareLink(item: draft) { Text("Share") }
                                Spacer()
                                Button("Clear", role: .destructive) { replace("") }
                            }
                        }
                    }
                    .buttonStyle(.borderless)
                    .padding()
                    .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: HexTheme.cardRadius))
                    Text("No computer needed. SOOR receives only the text you share or paste.")
                        .font(.soorBody(.footnote, size: 13)).foregroundStyle(HexTheme.textMuted)
                }
                .padding()
            }
            .scrollDismissesKeyboard(.interactively)
            .background(HexTheme.bgDeep)
            .navigationTitle("Voice draft")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    if editing {
                        Button("Done") { editing = false }
                    } else {
                        Button("Close") {
                            if draft.isEmpty { dismiss() } else { discard = true }
                        }
                    }
                }
            }
            .alert("Discard this draft?", isPresented: $discard) {
                Button("Keep editing", role: .cancel) {}
                Button("Clear", role: .destructive) { dismiss() }
            }
        }
        .environment(\.locale, InterfaceLanguage.current.locale)
        .tint(HexTheme.accent)
        .interactiveDismissDisabled(!draft.isEmpty)
    }
}
