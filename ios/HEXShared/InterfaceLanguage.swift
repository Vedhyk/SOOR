import SwiftUI

/// The UI language is independent of speech recognition and the user's key layouts.
nonisolated enum InterfaceLanguage: String, CaseIterable {
    case khmer = "km"
    case english = "en"

    static let key = "soor.interfaceLanguage"

    static func read(from defaults: UserDefaults?, key: String = InterfaceLanguage.key) -> Self {
        defaults?.string(forKey: key).flatMap(Self.init(rawValue:)) ?? .khmer
    }

    static var current: Self { read(from: KeyboardBridge.sharedDefaults) }
    var locale: Locale { Locale(identifier: rawValue) }

    // Foundation's localized strings and UIKit do not read the SwiftUI environment.
    private static let bundles = Dictionary(uniqueKeysWithValues: allCases.map { language in
        let bundle = Bundle.main.url(forResource: language.rawValue, withExtension: "lproj")
            .flatMap { Bundle(url: $0) }
        return (language, bundle ?? Bundle.main)
    })
    static var bundle: Bundle { bundles[current] ?? .main }
}

struct InterfaceLanguageSwitch: View {
    @AppStorage(InterfaceLanguage.key, store: KeyboardBridge.sharedDefaults)
    private var language = InterfaceLanguage.khmer

    var body: some View {
        Button {
            language = language == .khmer ? .english : .khmer
        } label: {
            HStack(spacing: 5) {
                Image(systemName: "globe")
                Text(verbatim: language == .khmer ? "EN" : "ខ្មែរ")
            }
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(HexTheme.accent)
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .frame(minWidth: 52, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("soor.interfaceLanguage")
        .accessibilityLabel(language == .khmer ? Text("Switch to English") : Text("Switch to Khmer"))
        .accessibilityValue(Text(verbatim: language == .khmer ? "ខ្មែរ" : "English"))
    }
}

enum SoorAppearance: String, CaseIterable {
    case system, light, dark
    static let key = "soor.appearance"
    static var current: Self {
        KeyboardBridge.sharedDefaults?.string(forKey: key).flatMap(Self.init(rawValue:)) ?? .system
    }
    var scheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
    var style: UIUserInterfaceStyle {
        switch self {
        case .system: .unspecified
        case .light: .light
        case .dark: .dark
        }
    }
}

struct AppearanceRow: View {
    @AppStorage(SoorAppearance.key, store: KeyboardBridge.sharedDefaults)
    private var appearance = SoorAppearance.system

    var body: some View {
        HStack(spacing: 10) {
            Label("Appearance", systemImage: "circle.lefthalf.filled")
                .foregroundStyle(HexTheme.textBase)
                .accessibilityHidden(true)
            Spacer(minLength: 4)
            Picker("Appearance", selection: $appearance) {
                Text("System").tag(SoorAppearance.system)
                Text("Light").tag(SoorAppearance.light)
                Text("Dark").tag(SoorAppearance.dark)
            }
            .pickerStyle(.menu)
            .tint(HexTheme.accent)
            .accessibilityIdentifier("soor.appearance")
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 50)
    }
}

extension Font {
    static func soor(_ style: Font.TextStyle, size: CGFloat) -> Font {
        .custom("KantumruyPro-Regular", size: size, relativeTo: style)
    }

    static func soorBody(_ style: Font.TextStyle, size: CGFloat) -> Font {
        .custom("NotoSansKhmer-Regular", size: size, relativeTo: style)
    }

    static func soorKey(_ size: CGFloat, weight: Font.Weight) -> Font {
        InterfaceLanguage.current == .khmer
            ? .custom("KantumruyPro-Regular", fixedSize: size).weight(weight)
            : .system(size: size, weight: weight)
    }
}
