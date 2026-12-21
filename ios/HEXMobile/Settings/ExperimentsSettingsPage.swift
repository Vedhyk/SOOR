import SwiftUI

/// Settings › Labs: unfinished features grouped by domain (Dictation, Output, Languages,
/// Keyboard layout, Typing), off until turned on, except Adaptive touch, Shift key targets,
/// Smart context autocorrect, Swipe typing in more languages, Trackpad haptics, and Steadier
/// key haptics, which are on until turned off. They live in the App Group so the keyboard reads
/// them too. Smart context autocorrect is the one with a download (`TypingLMDownload`), shown
/// under its switch.
struct ExperimentsSettingsPage: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var revision = 0
    @State private var cleanupAvailability = AppleIntelligenceCleanupAvailability.current
    @State private var adaptiveTouchStatus = AdaptiveTouchStatus.sessionOnly
    @State private var confirmingTouchReset = false
    @State private var signatureDraft = SignatureSettings().signedText

    private func toggleBinding(_ get: @escaping () -> Bool, _ set: @escaping (Bool) -> Void) -> Binding<Bool> {
        Binding(
            get: {
                _ = revision
                return get()
            },
            set: { value in
                set(value)
                revision += 1
            }
        )
    }

    private func keyboardBinding(_ keyPath: WritableKeyPath<FullKeyboardSettings, Bool>) -> Binding<Bool> {
        toggleBinding(
            { FullKeyboardSettings()[keyPath: keyPath] },
            {
                var current = FullKeyboardSettings()
                current[keyPath: keyPath] = $0
            }
        )
    }

    /// Adaptive touch as the keyboard runs it: on until turned off, though without Full
    /// Access only once turned on here (`AdaptiveTouchSettings.isEnabled(fullAccess:)`).
    private var adaptiveTouchOn: Bool {
        _ = revision
        return AdaptiveTouchSettings().isEnabled(fullAccess: KeyboardBridge().fullAccessSeenAt != nil)
    }

    private var keyboardThemesOn: Bool {
        _ = revision
        return FullKeyboardSettings().keyboardThemesEnabled
    }

    private var clipboardHistoryOn: Bool {
        _ = revision
        return ClipboardHistorySettings().isEnabled
    }

    /// Smart context autocorrect as the keyboard runs it: its switch, on an iPhone that runs it.
    private var cohereNanoOn: Bool {
        _ = revision
        return CohereNanoSettings().isEnabled
    }

    private var smartContextOn: Bool {
        _ = revision
        return FullKeyboardSettings().smartContextAutocorrect && TypingLMHardwareGate.isEligible()
    }

    private var spatialAutocorrectOn: Bool {
        _ = revision
        let settings = FullKeyboardSettings()
        return settings.autocorrect && settings.spatialAutocorrect
    }

    var body: some View {
        SettingsPageScaffold(title: "Labs") {
            dictationSection
            outputSection
            languagesSection
            ClipboardHistorySettingsSection(revision: $revision)
            layoutSection
            typingSection

            // Testers tell the team how an experiment went (absent without a report key).
            if Feedback.isAvailable {
                SettingsCard {
                    FeedbackRow(screen: "Settings › Labs", dictation: DictationController.shared)
                }
                .padding(.top, 8)
            }
        }
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: adaptiveTouchOn)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: keyboardThemesOn)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: clipboardHistoryOn)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: cohereNanoOn)
        .animation(HexMotion.settleAnimation(reduceMotion: reduceMotion), value: smartContextOn)
        .onAppear {
            cleanupAvailability = AppleIntelligenceCleanupAvailability.current
            refreshAdaptiveTouchStatus()
            revision += 1
        }
    }

    @ViewBuilder
    private var dictationSection: some View {
        SettingsSectionHeader(title: "Dictation")

        SettingsCard {
            whileDictatingRow
            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Two-language dictation", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Checks a second keyboard language and keeps the better match", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { TwoLanguageDictationSettings().isEnabled },
                    { TwoLanguageDictationSettings().isEnabled = $0 }
                )
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Show what goes in", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "The words over the keys are provisional: the text SOOR inserts can read differently. This shows that text for a moment before it goes in.", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { ShowWhatGoesInSettings().isEnabled },
                    { ShowWhatGoesInSettings().isEnabled = $0 }
                )
            )
            SettingsToggleRow(
                title: String(localized: "Live words from the speech model", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "The words over the keys come from the speech model that writes your text, so they read like what goes in. Uses more battery while you dictate.", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { ParakeetLiveWordsSettings().isEnabled },
                    { ParakeetLiveWordsSettings().isEnabled = $0 }
                )
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Voice isolation", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Lets Mic Mode in Control Center isolate your voice. Other audio may go quiet, and Bluetooth headphones may drop to call quality while you dictate.", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { VoiceIsolationSettings().isEnabled },
                    { VoiceIsolationSettings().isEnabled = $0 }
                )
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Clean up with Apple Intelligence", bundle: InterfaceLanguage.bundle),
                detail: cleanupAvailability.reason ?? String(localized: "Fixes misheard words on device", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { AppleIntelligenceCleanupSettings().isEnabled },
                    { AppleIntelligenceCleanupSettings().isEnabled = $0 }
                )
            )
            .disabled(!cleanupAvailability.isAvailable)

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "14-language speech model", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "On-device speech model for 14 languages including Arabic, Chinese, Japanese, Korean, Vietnamese, and Greek, with automatic language detection (~418 MB on Wi-Fi).", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { CohereNanoSettings().isEnabled },
                    { enabled in
                        CohereNanoSettings().isEnabled = enabled
                        if enabled {
                            CohereNanoDownload.shared.switchTurnedOn()
                        } else {
                            CohereNanoDownload.shared.switchTurnedOff()
                        }
                        DictationController.shared.cohereNanoChanged()
                    }
                )
            )

            if cohereNanoOn || CohereNanoDownload.shared.isInstalled {
                CohereNanoStatus(download: CohereNanoDownload.shared) {
                    DictationController.shared.cohereNanoChanged()
                    revision += 1
                }
            }
        }
    }

    private var whileDictatingRow: some View {
        let _ = revision
        let selected = WhileDictatingAudioSettings().behavior
        return VStack(alignment: .leading, spacing: 4) {
            SettingsAdaptiveRow(title: String(localized: "While dictating", bundle: InterfaceLanguage.bundle)) {
                Menu {
                    ForEach(WhileDictatingAudioBehavior.allCases, id: \.self) { candidate in
                        Button {
                            WhileDictatingAudioSettings().behavior = candidate
                            revision += 1
                        } label: {
                            if selected == candidate {
                                Label(candidate.label, systemImage: "checkmark")
                            } else {
                                Text(candidate.label)
                            }
                        }
                    }
                } label: {
                    SettingsMenuValue(value: selected.label)
                }
                .accessibilityLabel(String(localized: "While dictating", bundle: InterfaceLanguage.bundle))
            }
            Text("Controls other apps’ audio when SOOR records in the app, with the Action Button, or with Keep mic warm on. Without Keep mic warm, in-keyboard dictation may pause other audio.")
                .font(.footnote)
                .foregroundStyle(HexTheme.textMuted)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 50)
    }

    @ViewBuilder
    private var outputSection: some View {
        SettingsSectionHeader(title: "Output")

        SettingsCard {
            SettingsToggleRow(
                title: String(localized: "Signature", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Add a line to the end of each dictation, such as “Sent from SOOR”", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { SignatureSettings().isEnabled },
                    { SignatureSettings().isEnabled = $0 }
                )
            )

            if signatureOn {
                SettingsDivider()
                signatureTextRow
            }
        }
    }

    /// The saved line, or the draft while it could be saved: an invalid draft never replaces
    /// it, as on desktop and Android. Empty saves, and appends nothing.
    private var signatureTextRow: some View {
        let problem = Signature.textProblem(signatureDraft)
        return VStack(alignment: .leading, spacing: 4) {
            TextField(Signature.defaultText, text: $signatureDraft)
                .font(.body)
                .foregroundStyle(HexTheme.textBase)
                .autocorrectionDisabled()
                .submitLabel(.done)
                .onChange(of: signatureDraft) { _, value in
                    guard Signature.textProblem(value) == nil else { return }
                    SignatureSettings().signedText = value.trimmingCharacters(in: .whitespacesAndNewlines)
                }
                .accessibilityIdentifier("signature-text")
                .accessibilityLabel(String(localized: "Signature", bundle: InterfaceLanguage.bundle))
                .padding(.horizontal, 12)
                .frame(minHeight: 38)
                .background(
                    HexTheme.layer01,
                    in: RoundedRectangle(
                        cornerRadius: HexTheme.controlRadius,
                        style: .continuous
                    )
                )
            if let problem {
                Text(problem == .line
                    ? String(localized: "Use one line", bundle: InterfaceLanguage.bundle)
                    : String(localized: "Use 200 characters or fewer", bundle: InterfaceLanguage.bundle))
                    .font(.footnote)
                    .foregroundStyle(HexTheme.textMuted)
                    .accessibilityIdentifier("signature-text-problem")
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 50)
    }

    private var signatureOn: Bool {
        _ = revision
        return SignatureSettings().isEnabled
    }

    @ViewBuilder
    private var languagesSection: some View {
        SettingsSectionHeader(title: "Languages")

        SettingsCard {
            SettingsToggleRow(
                title: String(localized: "Hinglish (Hindi in Latin letters)", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Adds Hinglish to dictation languages", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { HinglishSettings().isEnabled },
                    { HinglishSettings().isEnabled = $0 }
                )
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Greeklish (Greek in Latin letters)", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Adds Greeklish to dictation languages", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { GreeklishSettings().isEnabled },
                    { GreeklishSettings().isEnabled = $0 }
                )
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Korean keyboard (두벌식)", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Adds 한국어, composing syllables as you type", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.koreanKeyboard)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Swipe typing in more languages", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "French and Polish, and German with German spatial autocorrect", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.swipeMoreLanguages)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "German spatial autocorrect", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Needs Spatial autocorrect", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.germanSpatialAutocorrect)
            )
            .disabled(!spatialAutocorrectOn)
        }
    }

    @ViewBuilder
    private var layoutSection: some View {
        SettingsSectionHeader(title: "Keyboard layout")

        SettingsCard {
            SettingsToggleRow(
                title: String(localized: "Comma and period keys", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Comma and period beside the space bar", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.commaPeriodKeys)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "No comma key", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Leaves the comma off the keys beside space and the 123 page, and keeps the period", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.noCommaKey)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Emoji favourites", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Hold an emoji in the panel to pin it above your frequently used ones", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.emojiFavourites)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Hold space to dictate", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Instead of moving the cursor. A slide still switches language, and a tap still types a space", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.holdSpaceDictates)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Numbers on row 1", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Hold a top-row letter and pull straight down to type its number", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.rowOneNumbers)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Dvorak punctuation keys", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Adds comma, period and semicolon keys to the English Dvorak keyboard", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.dvorakPunctuation)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Quick accents", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Holding a letter selects its main accent, so letting go types it. Slide to pick another.", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.quickAccents)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Punctuation on the period key", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Holding the period offers ? and ! as well as …", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.periodPunctuation)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "ABC under the emoji key", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "In the emoji panel, ABC takes the emoji key's place", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.emojiLettersUnderEmojiKey)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Key colors", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.keyboardThemesEnabled)
            )

            if keyboardThemesOn {
                SettingsDivider()
                KeyboardThemeRow(
                    theme: Binding(
                        get: {
                            _ = revision
                            return FullKeyboardSettings().keyboardTheme
                        },
                        set: { value in
                            FullKeyboardSettings().keyboardTheme = value
                            revision += 1
                        }
                    )
                )
            }

            // Only relevant on foldable hardware (iPhone Duo): hide on slab iPhones.
            if FullKeyboardView.isFoldable {
                SettingsDivider()

                SettingsToggleRow(
                    title: String(localized: "Join the keyboard when unfolded", bundle: InterfaceLanguage.bundle),
                    detail: String(localized: "On the iPhone Duo unfolded, keeps the keys on one keyboard instead of splitting them", bundle: InterfaceLanguage.bundle),
                    isOn: keyboardBinding(\.joinsKeyboardWhenUnfolded)
                )
            }
        }
    }

    @ViewBuilder
    private var typingSection: some View {
        SettingsSectionHeader(title: "Typing")

        SettingsCard {
            SettingsToggleRow(
                title: String(localized: "Smart context autocorrect", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Understands the sentence to catch wrong words across languages", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { FullKeyboardSettings().smartContextAutocorrect && TypingLMHardwareGate.isEligible() },
                    { enabled in
                        FullKeyboardSettings().smartContextAutocorrect = enabled
                        if enabled {
                            TypingLMDownload.shared.switchTurnedOn()
                        } else {
                            TypingLMDownload.shared.switchTurnedOff()
                        }
                    }
                )
            )
            .disabled(!TypingLMHardwareGate.isEligible())

            // Its model's state while it is on, and wherever the model is still on the
            // iPhone, so Remove is always in reach; on an iPhone that can't run it, why.
            if smartContextOn || !TypingLMHardwareGate.isEligible() || TypingLMDownload.shared.isInstalled {
                SmartContextStatus(download: TypingLMDownload.shared)
            }

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Adaptive touch", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Learns where you tap each key", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { AdaptiveTouchSettings().isEnabled(fullAccess: KeyboardBridge().fullAccessSeenAt != nil) },
                    { enabled in
                        AdaptiveTouchSettings().isEnabled = enabled
                        refreshAdaptiveTouchStatus()
                    }
                )
            )

            if adaptiveTouchOn {
                Text(adaptiveTouchStatusText)
                    .font(.footnote)
                    .foregroundStyle(HexTheme.textMuted)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 10)
                    .accessibilityIdentifier("adaptive-touch-status")

                SettingsDivider()

                SettingsToggleRow(
                    title: String(localized: "Shift key targets", bundle: InterfaceLanguage.bundle),
                    detail: String(localized: "Moves each key's tap area slightly to match where your thumbs land", bundle: InterfaceLanguage.bundle),
                    isOn: keyboardBinding(\.adaptiveTouchHitTest)
                )

                SettingsDivider()

                Button {
                    confirmingTouchReset = true
                } label: {
                    Text("Reset touch learning")
                        .font(.body)
                        .foregroundStyle(HexTheme.danger)
                        .frame(maxWidth: .infinity, minHeight: 50, alignment: .leading)
                        .padding(.horizontal, 16)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .confirmationDialog("Reset touch learning?", isPresented: $confirmingTouchReset, titleVisibility: .visible) {
                    Button("Reset touch learning", role: .destructive) {
                        AdaptiveTouchSettings().requestReset()
                        refreshAdaptiveTouchStatus()
                    }
                }
            }

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Two-thumb selection", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "On the space bar trackpad, a second thumb selects text", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.twoThumbSelection)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Trackpad haptics", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "On the space bar trackpad, ticks at words, lines, and edges", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.trackpadHaptics)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Steadier key haptics", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "A different way to play key taps. Try it if taps drop while you type fast.", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.coreHapticsKeyTicks)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Delete swiped words letter by letter", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.deletesSwipedWordsLetterByLetter)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Hide word suggestions", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Autocorrect still works", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.hideWordSuggestions)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Emoji shortcodes", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Type a colon and a name, like :pizza, to pick an emoji", bundle: InterfaceLanguage.bundle),
                isOn: keyboardBinding(\.emojiShortcodes)
            )

            SettingsDivider()

            SettingsToggleRow(
                title: String(localized: "Learn each language separately", bundle: InterfaceLanguage.bundle),
                detail: String(localized: "Learned words and fixes stay with their language", bundle: InterfaceLanguage.bundle),
                isOn: toggleBinding(
                    { TypingJournalSettings().learnsPerLanguage },
                    { TypingJournalSettings().learnsPerLanguage = $0 }
                )
            )
        }
    }

    private var adaptiveTouchStatusText: String {
        switch adaptiveTouchStatus {
        case .sessionOnly:
            String(localized: "Without Full Access, resets when the keyboard closes", bundle: InterfaceLanguage.bundle)
        case .learning(let taps):
            String(localized: "Learning: \(taps) of \(AdaptiveTouchModel.activeTaps) taps", bundle: InterfaceLanguage.bundle)
        case .active:
            String(localized: "Active, using your own key centers", bundle: InterfaceLanguage.bundle)
        }
    }

    private func refreshAdaptiveTouchStatus() {
        adaptiveTouchStatus = SettingsSnapshotFixture.adaptiveTouchStatus
            ?? AdaptiveTouchStatus.current(fullAccessConfirmed: KeyboardBridge().fullAccessSeenAt != nil)
    }
}

/// Experiments › Key colors: the colour the full keyboard's keys take while it's on.
struct KeyboardThemeRow: View {
    @Binding var theme: KeyboardTheme

    var body: some View {
        HStack(spacing: 12) {
            SettingsRowLabel(title: String(localized: "Color", bundle: InterfaceLanguage.bundle))
            Spacer(minLength: 8)
            Menu {
                ForEach(KeyboardTheme.allCases, id: \.self) { option in
                    Button {
                        theme = option
                    } label: {
                        if theme == option {
                            Label(option.name, systemImage: "checkmark")
                        } else {
                            Text(option.name)
                        }
                    }
                }
            } label: {
                SettingsMenuValue(value: theme.name)
            }
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 50)
    }
}
