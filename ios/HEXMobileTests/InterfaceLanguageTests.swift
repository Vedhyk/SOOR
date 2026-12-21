import XCTest
@testable import HEX

final class InterfaceLanguageTests: XCTestCase {
    @MainActor
    func testModelOfferRespectsDismissalInstallationAndPairing() throws {
        let name = "ModelOffer-\(UUID())"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        XCTAssertTrue(SpeechModelHomeCard.shows(enabled: true, fits: true, hold: nil, dismissed: false))
        XCTAssertFalse(SpeechModelHomeCard.shows(enabled: true, fits: true, hold: nil, dismissed: false, installed: true))
        XCTAssertFalse(SpeechModelHomeCard.shows(enabled: true, fits: true, hold: nil, dismissed: false, paired: true))
        SpeechModelHomeCard.dismiss(defaults)
        XCTAssertFalse(SpeechModelHomeCard.shows(enabled: true, fits: true, hold: nil,
                                                dismissed: SpeechModelHomeCard.isDismissed(UserDefaults(suiteName: name))))
    }

    func testAppearanceOverridesAndSystemFallback() {
        XCTAssertNil(SoorAppearance.system.scheme)
        XCTAssertEqual(SoorAppearance.system.style, .unspecified)
        XCTAssertEqual(SoorAppearance.light.style, .light)
        XCTAssertEqual(SoorAppearance.dark.style, .dark)
    }

    #if DEBUG && targetEnvironment(simulator)
    @MainActor
    func testRepairRequiresLegacyPreviewSettings() throws {
        let name = "LegacyPreview-\(UUID())"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        let kb = FullKeyboardSettings(defaults: defaults)
        let languages = LanguageSettings(defaults: defaults)
        kb.isEnabled = false
        SettingsSnapshotFixture.repairLegacyPreview(in: defaults)
        XCTAssertFalse(kb.isEnabled)
        kb.haptics = true
        kb.keyboardThemesEnabled = false
        kb.keyboardTheme = .automatic
        languages.keyboardLanguages = []
        DictationTranslationSettings(defaults: defaults).targetLanguage = "ja"
        SettingsSnapshotFixture.repairLegacyPreview(in: defaults)
        XCTAssertTrue(kb.isEnabled)
        XCTAssertFalse(kb.haptics)
        XCTAssertEqual(kb.effectiveKeyboardTheme, .soor)
        XCTAssertEqual(languages.keyboardLanguages, [.khmer, .english])
        XCTAssertEqual(languages.currentKeyboardLanguage, .khmer)
    }
    #endif

    func testFreshInstallAndUnsupportedValuesUseKhmer() throws {
        XCTAssertEqual(InterfaceLanguage.read(from: nil), .khmer)
        let suite = "LanguageTests-\(UUID())"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        // The scheme's English fixture override must not affect this simulated installation.
        let key = suite + "." + InterfaceLanguage.key
        XCTAssertEqual(InterfaceLanguage.read(from: defaults, key: key), .khmer)
        defaults.set("invalid", forKey: key)
        XCTAssertEqual(InterfaceLanguage.read(from: defaults, key: key), .khmer)
        for choice in [InterfaceLanguage.english, .khmer] {
            defaults.set(choice.rawValue, forKey: key)
            let reopened = try XCTUnwrap(UserDefaults(suiteName: suite))
            XCTAssertEqual(InterfaceLanguage.read(from: reopened, key: key), choice)
        }
    }

    func testAppAndKeyboardBundleBothLanguages() throws {
        let plugins = try XCTUnwrap(Bundle.main.builtInPlugInsURL)
        let keyboard = try XCTUnwrap(Bundle(url: plugins.appendingPathComponent("HEXKeyboard.appex")))
        for target in [Bundle.main, keyboard] {
            for (language, label) in [("km", "ការកំណត់"), ("en", "Settings")] {
                let url = try XCTUnwrap(target.url(forResource: language, withExtension: "lproj"))
                let bundle = try XCTUnwrap(Bundle(url: url))
                XCTAssertEqual(bundle.localizedString(forKey: "Settings", value: "missing", table: nil), label)
            }
        }
    }
}
