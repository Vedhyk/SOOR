import SwiftUI
import UIKit

/// Which keyboard Hex shows: the full keyboard (letters, with a Hex key to dictate) or the
/// dictation bar. Stored as `FullKeyboardSettings.isEnabled`.
private enum KeyboardChoice: CaseIterable {
    case full
    case dictationBar

    var label: String {
        switch self {
        case .full: String(localized: "Full", bundle: InterfaceLanguage.bundle)
        case .dictationBar: String(localized: "Dictation bar", bundle: InterfaceLanguage.bundle)
        }
    }
}

/// Settings › Keyboard › Auto-start, while the dictation bar is chosen.
private extension DictationBarAutoStart {
    var label: String {
        switch self {
        case .never: String(localized: "Never", bundle: InterfaceLanguage.bundle)
        case .whenSwitching: String(localized: "On switch", bundle: InterfaceLanguage.bundle)
        case .always: String(localized: "Always", bundle: InterfaceLanguage.bundle)
        }
    }

    var detail: String {
        switch self {
        case .never: String(localized: "Tap Dictate to start", bundle: InterfaceLanguage.bundle)
        case .whenSwitching: String(localized: "When you switch to SOOR", bundle: InterfaceLanguage.bundle)
        case .always: String(localized: "Each time the dictation bar opens", bundle: InterfaceLanguage.bundle)
        }
    }
}

private extension KeyHapticStrength {
    var label: String {
        switch self {
        case .light: String(localized: "Light", bundle: InterfaceLanguage.bundle)
        case .medium: String(localized: "Medium", bundle: InterfaceLanguage.bundle)
        case .strong: String(localized: "Strong", bundle: InterfaceLanguage.bundle)
        }
    }
}

private enum HexKeySide: CaseIterable {
    case left
    case right

    var label: String {
        switch self {
        case .left: String(localized: "Left", bundle: InterfaceLanguage.bundle)
        case .right: String(localized: "Right", bundle: InterfaceLanguage.bundle)
        }
    }
}

/// Settings › Keyboard: grouped by task into Layout, Typing, Feedback and Emoji so the page scans
/// cleanly instead of one 11-row card.
struct KeyboardSettingsPage: View {
    /// `KeyboardSetupMonitor.fullAccessOn`.
    let fullAccessOn: Bool
    var needsAllowPasteSetting = false
    var onDismissAllowPasteSetting: () -> Void = {}
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var revision = 0
    @State private var emojiHistoryEmpty = EmojiUsageStore().isEmpty
    @State private var confirmingClearEmoji = false
    @State private var practiceText = ""

    private var settings: FullKeyboardSettings { FullKeyboardSettings() }

    /// Hex is an iPhone app, so on an iPad its idiom says phone; the device's model doesn't.
    /// There the keyboard has Apple's iPad rows: no number row, and key flicks instead.
    private static let runsOnIPad = UIDevice.current.model.hasPrefix("iPad")

    private var fullKeyboard: Bool {
        _ = revision
        return settings.isEnabled
    }

    private var autocorrect: Bool {
        _ = revision
        return settings.autocorrect
    }

    private var haptics: Bool {
        _ = revision
        return settings.haptics
    }

    /// The emoji key or the strip's emoji suggestions: either keeps the emoji history.
    private var emoji: Bool {
        _ = revision
        return settings.emojiKey || (fullKeyboard && settings.emojiSuggestions)
    }

    private func binding<T>(_ keyPath: WritableKeyPath<FullKeyboardSettings, T>) -> Binding<T> {
        Binding(
            get: {
                _ = revision
                return FullKeyboardSettings()[keyPath: keyPath]
            },
            set: { value in
                var current = FullKeyboardSettings()
                current[keyPath: keyPath] = value
                revision += 1
            }
        )
    }

    /// Choosing a Strength plays one key tick at it, as the keyboard's keys will feel.
    private func previewKeyTick(_ strength: KeyHapticStrength) {
        UIImpactFeedbackGenerator(style: FullKeyboardView.keyTickStyle(strength))
            .impactOccurred(intensity: FullKeyboardView.keyTickIntensity(strength))
    }

    /// The detail of a row that needs Full Access: none while it's on, and while it isn't, that
    /// the row needs it (as Swipe typing says it needs the full keyboard).
    private var fullAccessNeed: String? {
        fullAccessOn ? nil : String(localized: "Needs Full Access", bundle: InterfaceLanguage.bundle)
    }

    /// Swipe typing's detail: the layouts that swipe.
    private var swipeLanguages: String {
        _ = revision
        let current = FullKeyboardSettings()
        guard current.swipeMoreLanguages else { return String(localized: "English and Spanish only", bundle: InterfaceLanguage.bundle) }
        guard current.spatialAutocorrect, current.germanSpatialAutocorrect else {
            return String(localized: "English, Spanish, French and Polish", bundle: InterfaceLanguage.bundle)
        }
        return String(localized: "English, Spanish, French, Polish and German", bundle: InterfaceLanguage.bundle)
    }

    var body: some View {
        SettingsPageScaffold(title: "Keyboard") {
            if needsAllowPasteSetting {
                AllowPasteBanner(
                    openSettings: {
                        if let url = URL(string: UIApplication.openSettingsURLString) {
                            openURL(url)
                        }
                    },
                    dismiss: onDismissAllowPasteSetting
                )
            }

            // Layout: mode, languages, Hex key placement, number row.
            SettingsCard {
                SettingsAdaptiveRow(
                    title: String(localized: "Keyboard", bundle: InterfaceLanguage.bundle),
                    detail: fullKeyboard ? nil : fullAccessNeed
                ) {
                    SettingsSegments(
                        items: KeyboardChoice.allCases,
                        selected: fullKeyboard ? .full : .dictationBar,
                        label: \.label,
                        onSelect: { choice in
                            FullKeyboardSettings().isEnabled = choice == .full
                            revision += 1
                        }
                    )
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .frame(minHeight: 50)

                if !fullKeyboard {
                    SettingsDivider()

                    let autoStart = { _ = revision; return settings.dictationBarAutoStart }()
                    SettingsAdaptiveRow(title: String(localized: "Auto-start", bundle: InterfaceLanguage.bundle), detail: autoStart.detail) {
                        SettingsSegments(
                            items: DictationBarAutoStart.allCases,
                            selected: autoStart,
                            label: \.label,
                            onSelect: { choice in
                                FullKeyboardSettings().dictationBarAutoStart = choice
                                revision += 1
                            }
                        )
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .frame(minHeight: 50)
                }

                if fullKeyboard {
                    KeyboardLanguagesRow()

                    SettingsDivider()

                    let hexOnLeft = { _ = revision; return settings.hexKeyOnLeft }()
                    SettingsAdaptiveRow(title: String(localized: "SOOR key", bundle: InterfaceLanguage.bundle)) {
                        SettingsSegments(
                            items: HexKeySide.allCases,
                            selected: hexOnLeft ? .left : .right,
                            label: \.label,
                            onSelect: { side in
                                FullKeyboardSettings().hexKeyOnLeft = side == .left
                                revision += 1
                            }
                        )
                    }
                    .padding(.horizontal, 16)
                    .frame(minHeight: 50)

                    SettingsDivider()

                    KeyboardThemeRow(
                        theme: Binding(
                            get: {
                                _ = revision
                                let current = FullKeyboardSettings()
                                return current.keyboardThemesEnabled ? current.keyboardTheme : .automatic
                            },
                            set: { value in
                                let current = FullKeyboardSettings()
                                current.keyboardTheme = value
                                current.keyboardThemesEnabled = value != .automatic
                                revision += 1
                            }
                        )
                    )

                    SettingsDivider()

                    if Self.runsOnIPad {
                        SettingsToggleRow(
                            title: String(localized: "Key flicks", bundle: InterfaceLanguage.bundle),
                            detail: String(localized: "Pull a key down to type the character above its letter", bundle: InterfaceLanguage.bundle),
                            isOn: binding(\.keyFlicks)
                        )
                    } else {
                        SettingsToggleRow(
                            title: String(localized: "Number row", bundle: InterfaceLanguage.bundle),
                            detail: String(localized: "Shows 1 to 0 above the letters", bundle: InterfaceLanguage.bundle),
                            isOn: binding(\.numberRow)
                        )
                    }
                }
            }

            // Typing: autocorrect, swipe, vocabulary.
            if fullKeyboard {
                SettingsSectionHeader(title: "Typing")

                SettingsCard {
                    SettingsToggleRow(
                        title: String(localized: "Auto-capitalization", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.autoCapitalization)
                    )

                    SettingsDivider()

                    SettingsToggleRow(
                        title: String(localized: "Autocorrect", bundle: InterfaceLanguage.bundle),
                        detail: String(localized: "Fixes typos when you press space", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.autocorrect)
                    )

                    if autocorrect {
                        SettingsDivider()

                        SettingsToggleRow(
                            title: String(localized: "Spatial autocorrect", bundle: InterfaceLanguage.bundle),
                            detail: String(localized: "English, Spanish, French and Polish only", bundle: InterfaceLanguage.bundle),
                            isOn: binding(\.spatialAutocorrect)
                        )
                    }

                    SettingsDivider()

                    SettingsToggleRow(
                        title: String(localized: "Swipe typing", bundle: InterfaceLanguage.bundle),
                        detail: swipeLanguages,
                        isOn: binding(\.swipeTyping)
                    )

                    SettingsDivider()

                    SettingsToggleRow(
                        title: String(localized: "Suggest swear words", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.suggestSwearWords)
                    )

                    SettingsDivider()

                    KeyboardVocabularyRow()
                }
            }

            // Feedback: key pop-ups and haptics. Emoji has its own card below.
            SettingsSectionHeader(title: "Feedback")

            SettingsCard {
                if fullKeyboard {
                    SettingsToggleRow(
                        title: String(localized: "Key pop-ups", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.keyPopups)
                    )

                    SettingsDivider()

                    SettingsToggleRow(
                        title: String(localized: "Animate suggestions", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.animateSuggestions)
                    )

                    SettingsDivider()
                }

                SettingsToggleRow(
                    title: String(localized: "Haptics", bundle: InterfaceLanguage.bundle),
                    detail: fullAccessNeed,
                    isOn: binding(\.haptics)
                )

                if haptics {
                    SettingsDivider()

                    let strength = { _ = revision; return settings.hapticStrength }()
                    SettingsAdaptiveRow(title: String(localized: "Strength", bundle: InterfaceLanguage.bundle)) {
                        SettingsSegments(
                            items: KeyHapticStrength.allCases,
                            selected: strength,
                            label: \.label,
                            onSelect: { choice in
                                FullKeyboardSettings().hapticStrength = choice
                                revision += 1
                                previewKeyTick(choice)
                            }
                        )
                    }
                    .padding(.horizontal, 16)
                    .frame(minHeight: 50)
                }
            }

            SettingsSectionHeader(title: "Emoji")

            SettingsCard {
                SettingsToggleRow(
                    title: String(localized: "Emoji key", bundle: InterfaceLanguage.bundle),
                    detail: fullKeyboard
                        ? String(localized: "Opens all emoji from the keyboard", bundle: InterfaceLanguage.bundle)
                        : String(localized: "An emoji key on the dictation bar", bundle: InterfaceLanguage.bundle),
                    isOn: binding(\.emojiKey)
                )

                // The dictation bar has no strip to suggest in.
                if fullKeyboard {
                    SettingsDivider()

                    SettingsToggleRow(
                        title: String(localized: "Emoji suggestions", bundle: InterfaceLanguage.bundle),
                        detail: String(localized: "Suggests 😭 as you type cry", bundle: InterfaceLanguage.bundle),
                        isOn: binding(\.emojiSuggestions)
                    )
                }

                if emoji {
                    SettingsDivider()
                    Button {
                        confirmingClearEmoji = true
                    } label: {
                        Text("Clear emoji history")
                            .font(.soor(.body, size: 17))
                            .foregroundStyle(emojiHistoryEmpty ? HexTheme.textFaint : HexTheme.danger)
                            .frame(maxWidth: .infinity, minHeight: 50, alignment: .leading)
                            .padding(.horizontal, 16)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .disabled(emojiHistoryEmpty)
                    .confirmationDialog("Clear emoji history?", isPresented: $confirmingClearEmoji, titleVisibility: .visible) {
                        Button("Clear", role: .destructive) {
                            EmojiUsageStore().clear()
                            emojiHistoryEmpty = true
                        }
                    }
                }
            }

            TextField("Test keyboard…", text: $practiceText, axis: .vertical)
                .font(.soor(.body, size: 17))
                .foregroundStyle(HexTheme.textBase)
                .lineLimit(1...4)
                .padding(.horizontal, 16)
                .padding(.vertical, 13)
                .background(
                    HexTheme.bgBase,
                    in: RoundedRectangle(cornerRadius: HexTheme.cardRadius, style: .continuous)
                )
        }
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: fullKeyboard)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: autocorrect)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: haptics)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: emoji)
        .onAppear {
            emojiHistoryEmpty = EmojiUsageStore().isEmpty
            revision += 1
        }
    }
}
