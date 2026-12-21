import SwiftUI

enum HexTheme {
    // SOOR semantic colors, shared by the app and extensions.
    // Match the semantic roles in src/rune_ui/controls/soor.rs.
    private static func adaptive(_ light: Int, _ dark: Int) -> Color {
        Color(uiColor: UIColor { traits in
            let rgb = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(red: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
                           blue: CGFloat(rgb & 255) / 255, alpha: 1)
        })
    }

    static let bgDeep = adaptive(0xF7F7F9, 0x131720)
    static let bgBase = adaptive(0xFFFFFF, 0x191F2A)
    static let layer01 = adaptive(0xEEEFF3, 0x232936)
    static let layer02 = adaptive(0xE2E5EC, 0x2B3241)
    static let textBase = adaptive(0x131720, 0xF5F5F7)
    static let textMuted = adaptive(0x495262, 0xA8ADB8)
    static let textFaint = adaptive(0x626B78, 0xA8ADB8)
    static let borderWeak = adaptive(0xDFE2E8, 0x363E4C)
    static let borderStrong = adaptive(0xB7BDC7, 0x495366)
    static let accent = adaptive(0x805216, 0xFFD166)
    static let bgContrast = soorBrass
    static let textContrast = obsidianInk

    static let danger = Color(red: 0xE5 / 255.0, green: 0x4D / 255.0, blue: 0x42 / 255.0)
    static let dangerSurface = Color(red: 0xE5 / 255.0, green: 0x4D / 255.0, blue: 0x42 / 255.0).opacity(0.14)
    static let warmMic = angkorGold
    static let success = Color(red: 0x34 / 255.0, green: 0xC7 / 255.0, blue: 0x59 / 255.0)

    static let warmPearl = goldHighlight
    static let agentBlue = angkorGold

    // Official SOOR Brandkit — Obsidian Ink & Angkor Gold palette.
    static let obsidianInk = Color(red: 0x09 / 255.0, green: 0x0F / 255.0, blue: 0x1B / 255.0)
    static let ink900 = Color(red: 0x13 / 255.0, green: 0x17 / 255.0, blue: 0x20 / 255.0)
    static let ink850 = Color(red: 0x18 / 255.0, green: 0x23 / 255.0, blue: 0x36 / 255.0)
    static let ink800 = Color(red: 0x20 / 255.0, green: 0x29 / 255.0, blue: 0x3A / 255.0)
    static let ink700 = Color(red: 0x2B / 255.0, green: 0x36 / 255.0, blue: 0x4A / 255.0)
    static let angkorGold = Color(red: 0xFF / 255.0, green: 0xD1 / 255.0, blue: 0x75 / 255.0)
    static let soorBrass = Color(red: 0xE5 / 255.0, green: 0xA9 / 255.0, blue: 0x3B / 255.0)
    static let goldHighlight = Color(red: 0xFF / 255.0, green: 0xF2 / 255.0, blue: 0xC2 / 255.0)

    static let cardRadius: CGFloat = 18
    static let controlRadius: CGFloat = 8.5
    /// The horizontal inset of every full-screen page and sheet in the app.
    static let pageMargin: CGFloat = 16

    static func formatClock(_ seconds: TimeInterval) -> String {
        let clamped = max(0, Int(seconds))
        return String(format: "%d:%02d", clamped / 60, clamped % 60)
    }

    static func formatRemaining(_ seconds: TimeInterval) -> String {
        let clamped = max(0, Int(ceil(seconds)))
        if clamped >= 3600 {
            let mins = (clamped % 3600) / 60
            return mins == 0 ? "\(clamped / 3600)h" : "\(clamped / 3600)h \(mins)m"
        }
        if clamped >= 90 {
            return "\((clamped + 59) / 60)m"
        }
        return formatClock(TimeInterval(clamped))
    }
}

/// Critically damped `(duration, bounce: 0)` springs shared across Hex iPhone surfaces.
enum HexMotion {
    static let stageDuration: Double = 0.28
    static let settleDuration: Double = 0.30
    static let trayDuration: Double = 0.25
    static let reducedDuration: Double = 0.18

    static let stage = Animation.spring(duration: stageDuration, bounce: 0.0)
    static let settle = Animation.spring(duration: settleDuration, bounce: 0.0)
    static let tray = Animation.spring(duration: trayDuration, bounce: 0.0)
    static let reducedFade = Animation.easeInOut(duration: reducedDuration)

    static func stageAnimation(reduceMotion: Bool) -> Animation {
        reduceMotion ? reducedFade : stage
    }

    static func settleAnimation(reduceMotion: Bool) -> Animation {
        reduceMotion ? reducedFade : settle
    }

    static func trayAnimation(reduceMotion: Bool) -> Animation {
        reduceMotion ? reducedFade : tray
    }
}

/// Keeps a control permanently mounted and drives its visibility continuously via
/// opacity, subtle scale (`>= 0.90`), and soft blur (`<= 4 pt`), so interrupted
/// transitions retarget velocity smoothly and never flash in or out in one frame.
struct HexControlReveal: ViewModifier {
    var shown: Bool
    var reduceMotion: Bool
    var scale: CGFloat = 0.92
    var blur: CGFloat = 2.5
    var anchor: UnitPoint = .center

    @ViewBuilder
    func body(content: Content) -> some View {
        let base = content
            .opacity(shown ? 1.0 : 0.0)
            .scaleEffect(shown || reduceMotion ? 1.0 : scale, anchor: anchor)
            .allowsHitTesting(shown)
            .accessibilityHidden(!shown)
        if blur > 0 {
            base.blur(radius: (shown || reduceMotion) ? 0.0 : blur)
        } else {
            base
        }
    }
}

/// Keeps a top-bar tray or status item permanently mounted in a `ZStack` and
/// reveals it smoothly without layout jumps.
struct HexTrayReveal: ViewModifier {
    var shown: Bool
    var reduceMotion: Bool
    var offsetY: CGFloat = 3.5

    func body(content: Content) -> some View {
        content
            .opacity(shown ? 1.0 : 0.0)
            .offset(y: (shown || reduceMotion) ? 0.0 : offsetY)
            .blur(radius: (shown || reduceMotion) ? 0.0 : 2.5)
            .allowsHitTesting(shown)
            .accessibilityHidden(!shown)
    }
}

/// Soft recessed capsule well for `DotScopeView` that adapts naturally to both
/// dark and light host platters without opaque black holes or heavy box strokes.
struct HexRecessedWell: View {
    var isDark: Bool

    var body: some View {
        Capsule()
            .fill(isDark ? Color.white.opacity(0.05) : Color.black.opacity(0.055))
            .overlay(alignment: .top) {
                Capsule()
                    .strokeBorder(
                        LinearGradient(
                            colors: [
                                Color.black.opacity(isDark ? 0.30 : 0.09),
                                Color.clear,
                                Color.white.opacity(isDark ? 0.065 : 0.50),
                            ],
                            startPoint: .top,
                            endPoint: .bottom
                        ),
                        lineWidth: 0.75
                    )
            }
    }
}

extension View {
    func hexControlReveal(
        _ shown: Bool,
        reduceMotion: Bool,
        scale: CGFloat = 0.92,
        blur: CGFloat = 2.5,
        anchor: UnitPoint = .center
    ) -> some View {
        modifier(
            HexControlReveal(
                shown: shown,
                reduceMotion: reduceMotion,
                scale: scale,
                blur: blur,
                anchor: anchor
            )
        )
    }

    func hexTrayReveal(_ shown: Bool, reduceMotion: Bool, offsetY: CGFloat = 3.5) -> some View {
        modifier(HexTrayReveal(shown: shown, reduceMotion: reduceMotion, offsetY: offsetY))
    }

    /// Soft horizontal fade mask on scroll strips so chips never crop hard at edges.
    func hexHorizontalEdgeFade(leading: CGFloat = 14, trailing: CGFloat = 18) -> some View {
        mask {
            GeometryReader { geo in
                let w = max(1, geo.size.width)
                let l = min(0.25, max(0, leading / w))
                let r = max(0.75, min(1, 1 - trailing / w))
                LinearGradient(
                    stops: [
                        .init(color: .clear, location: 0),
                        .init(color: .black, location: l),
                        .init(color: .black, location: r),
                        .init(color: .clear, location: 1),
                    ],
                    startPoint: .leading,
                    endPoint: .trailing
                )
            }
        }
    }
}

struct HexStatusDot: View {
    var color: Color
    var size: CGFloat = 7

    var body: some View {
        Circle()
            .fill(color)
            .frame(width: size, height: size)
    }
}

/// SOOR's Angkor-silhouette brand mark (matches `android/app/src/main/res/drawable/hex_mark.xml`).
struct HexMarkView: View {
    var size: CGFloat = 20
    var color: Color = HexTheme.textBase
    var coreColor: Color? = nil

    var body: some View {
        Canvas { context, canvasSize in
            let side = min(canvasSize.width, canvasSize.height)
            let s = side / 36.0
            let ox = (canvasSize.width - side) / 2.0
            let oy = (canvasSize.height - side) / 2.0
            func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
                CGPoint(x: ox + x * s, y: oy + y * s)
            }

            // Silhouette: M2 25v-6l2-5 2 5v3h2V14l2-6 2 6v5h3V10l3-7 3 7v9h3v-5l2-6 2 6v8h2v-3l2-5 2 5v6H21v-3a3 3 0 0 0-6 0v3z
            var crown = Path()
            crown.move(to: pt(2, 25))
            crown.addLine(to: pt(2, 19))
            crown.addLine(to: pt(4, 14))
            crown.addLine(to: pt(6, 19))
            crown.addLine(to: pt(6, 22))
            crown.addLine(to: pt(8, 22))
            crown.addLine(to: pt(8, 14))
            crown.addLine(to: pt(10, 8))
            crown.addLine(to: pt(12, 14))
            crown.addLine(to: pt(12, 19))
            crown.addLine(to: pt(15, 19))
            crown.addLine(to: pt(15, 10))
            crown.addLine(to: pt(18, 3))
            crown.addLine(to: pt(21, 10))
            crown.addLine(to: pt(21, 19))
            crown.addLine(to: pt(24, 19))
            crown.addLine(to: pt(24, 14))
            crown.addLine(to: pt(26, 8))
            crown.addLine(to: pt(28, 14))
            crown.addLine(to: pt(28, 22))
            crown.addLine(to: pt(30, 22))
            crown.addLine(to: pt(30, 19))
            crown.addLine(to: pt(32, 14))
            crown.addLine(to: pt(34, 19))
            crown.addLine(to: pt(34, 25))
            crown.addLine(to: pt(21, 25))
            crown.addLine(to: pt(21, 22))
            crown.addArc(
                center: pt(18, 22),
                radius: 3 * s,
                startAngle: .degrees(0),
                endAngle: .degrees(180),
                clockwise: true
            )
            crown.addLine(to: pt(15, 25))
            crown.closeSubpath()

            // Reflection bars: M3 27h30v2H3z and M7 31h22v2H7z
            var bars = Path()
            bars.addRect(CGRect(x: ox + 3 * s, y: oy + 27 * s, width: 30 * s, height: 2 * s))
            bars.addRect(CGRect(x: ox + 7 * s, y: oy + 31 * s, width: 22 * s, height: 2 * s))

            context.fill(crown, with: .color(color))
            context.fill(bars, with: .color(coreColor ?? color))
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// Static braided dot-matrix glyph for WidgetKit / Live Activity surfaces
/// where SpringBoard renders archived display lists rather than Metal drawables.
struct HexDotMatrixBadge: View {
    var columns: Int = 21
    var rows: Int = 7
    var pitch: CGFloat = 2.6
    var cooling: Bool = false

    var body: some View {
        Canvas { context, size in
            let midX = size.width * 0.5
            let midY = size.height * 0.5
            let halfRows = CGFloat(rows - 1) * 0.5
            let halfCols = CGFloat(columns - 1) * 0.5
            let tint = cooling
                ? SIMD3<Double>(0.76, 0.85, 0.98)
                : SIMD3<Double>(0.96, 0.93, 0.87)

            for i in 0..<columns {
                let xn = Double(i) / Double(max(1, columns - 1))
                let edge = sin(.pi * xn)
                let amp = (0.35 + 0.65 * sin(.pi * xn)) * Double(halfRows * 0.82)
                let yA = Double(halfRows) + amp * sin(2.0 * .pi * 1.45 * xn - 0.5)
                let yB = Double(halfRows) - amp * sin(2.0 * .pi * 1.45 * xn - 0.5)

                for j in 0..<rows {
                    let dA = abs(Double(j) - yA)
                    let dB = abs(Double(j) - yB)
                    let litA = exp(-(dA * dA) / 0.42)
                    let litB = exp(-(dB * dB) / 0.42)
                    let power = min(1.0, (1.0 - (1.0 - litA) * (1.0 - litB)) * (0.25 + 0.75 * edge))
                    let alpha = 0.07 * edge + 0.89 * pow(power, 0.9)
                    let r = (0.26 + 0.16 * pow(power, 0.6)) * Double(pitch)
                    let cx = midX + (CGFloat(i) - halfCols) * pitch
                    let cy = midY + (CGFloat(j) - halfRows) * pitch
                    let rect = CGRect(x: cx - r, y: cy - r, width: r * 2, height: r * 2)
                    context.fill(
                        Path(ellipseIn: rect),
                        with: .color(Color(red: tint.x, green: tint.y, blue: tint.z, opacity: alpha))
                    )
                }
            }
        }
        .frame(
            width: CGFloat(columns - 1) * pitch + 8,
            height: CGFloat(rows - 1) * pitch + 8
        )
        .accessibilityHidden(true)
    }
}
