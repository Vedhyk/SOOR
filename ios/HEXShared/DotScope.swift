import Metal
import QuartzCore
import SwiftUI
import UIKit

// MARK: - Analytical Spring (`src/spring.rs`)

nonisolated struct DotSpringSpec: Equatable, Sendable {
    var duration: Float
    var bounce: Float

    static let reducedFade = DotSpringSpec(duration: 0.18, bounce: 0.0)

    var omega: Float {
        (2.0 * .pi) / max(duration, 0.01)
    }

    var zeta: Float {
        if bounce >= 0 {
            return max(1.0 - bounce, 0.0)
        }
        return 1.0 / max(1.0 + bounce, 0.01)
    }
}

nonisolated struct DotSpring: Equatable, Sendable {
    private static let criticalTolerance: Float = 1e-4

    var x: Float
    var v: Float = 0
    var target: Float

    init(at value: Float) {
        self.x = value
        self.v = 0
        self.target = value
    }

    mutating func jump(_ value: Float) {
        x = value
        v = 0
        target = value
    }

    mutating func step(to newTarget: Float, spec: DotSpringSpec, dt: Float) {
        target = newTarget
        guard dt > 0, dt.isFinite else { return }

        let omega = spec.omega
        let zeta = spec.zeta
        let x0 = x - target
        let v0 = v

        if zeta < 1.0 - Self.criticalTolerance {
            let decay = zeta * omega
            let omegaD = omega * sqrt(1.0 - zeta * zeta)
            let expTerm = exp(-decay * dt)
            let s = sin(omegaD * dt)
            let c = cos(omegaD * dt)
            let sinOverD = s / omegaD
            x = target + expTerm * (x0 * (c + decay * sinOverD) + v0 * sinOverD)
            v = expTerm * (-x0 * omega * omega * sinOverD + v0 * (c - decay * sinOverD))
        } else if zeta > 1.0 + Self.criticalTolerance {
            let root = sqrt(zeta * zeta - 1.0)
            let rootSum = zeta + root
            let slowRoot = -omega / rootSum
            let fastRoot = -omega * rootSum
            let denom = slowRoot - fastRoot
            let slowExp = exp(slowRoot * dt)
            let fastExp = exp(fastRoot * dt)
            let p00 = (-fastRoot * slowExp + slowRoot * fastExp) / denom
            let p01 = (slowExp - fastExp) / denom
            let p10 = slowRoot * fastRoot * (fastExp - slowExp) / denom
            let p11 = (slowRoot * slowExp - fastRoot * fastExp) / denom
            x = target + p00 * x0 + p01 * v0
            v = p10 * x0 + p11 * v0
        } else {
            let expTerm = exp(-omega * dt)
            let c = v0 + omega * x0
            x = target + (x0 + c * dt) * expTerm
            v = (v0 - omega * c * dt) * expTerm
        }
    }
}

// MARK: - Auto Level (`src/dot_scope.rs`)

nonisolated struct DotScopeAutoLevel: Equatable, Sendable {
    private static let minSpan: Float = 16.0
    private static let range: Float = 24.0
    private static let roomMargin: Float = 5.0
    private static let attack: Float = 0.04
    private static let roomFall: Float = 0.30
    private static let roomRise: Float = 6.0

    var peak: Float = -30.0
    var room: Float = -55.0

    mutating func step(loudness: Float, dt: Float, release: Float, noiseFloor: Float) -> Float {
        let db = max(loudness, -120.0)
        func follow(_ value: inout Float, _ target: Float, _ time: Float) {
            value += (target - value) * (1.0 - exp(-dt / max(time, 1e-3)))
        }
        follow(&room, db, db < room ? Self.roomFall : Self.roomRise)
        let lowest = max(room, noiseFloor) + Self.minSpan
        if db > peak {
            follow(&peak, db, Self.attack)
        } else {
            follow(&peak, lowest, release)
        }
        peak = max(peak, lowest)
        let low = max(max(room, noiseFloor) + Self.roomMargin, peak - Self.range)
        return min(1.0, max(0.0, (db - low) / max(peak - low, 1.0)))
    }
}

// MARK: - Tuning & Stage (`src/dot_scope.rs`, `src/dot_scope/scope.rs`)

nonisolated enum DotScopeStage: Equatable, Sendable {
    case idle
    case starting
    case recording
    case processing
    case done
    case failed
}

nonisolated struct DotScopeTuning: Equatable, Sendable {
    static let maxColumns = 192
    static let maxRows = 21
    static let maxDots = 4096

    var columns: Int = 43
    var rows: Int = 9
    var spacing: Float = 2.6
    var width: Float = 112.0
    var idleWidth: Float = 112.0
    var processingWidth: Float = 76.0
    var height: Float = 26.0
    var fitsBounds: Bool = false
    var leadingInset: Float = 0.0
    var trailingInset: Float = 0.0
    var windowFade: Float = 0.0
    var braidSpeed: Float = 1.0
    var helixCycles: Float = 1.6
    var gain: Float = 1.0
    var response: Float = 6.5
    var release: Float = 0.15
    var historySpeed: Float = 150.0
    var phosphor: Float = 0.60
    var glow: Float = 1.0
    var saturation: Float = 1.0
    var shimmerPass: Float = 0.55
    var shimmer: Float = 1.0
    var transition: Float = 0.28
    var bounce: Float = 0.08
    var autoLevel: Bool = true
    var autoRelease: Float = 3.0
    var noiseFloor: Float = -60.0

    static let hud = DotScopeTuning()

    /// Even-margin sizing matching `dictation_indicator::fill_island`.
    static func sized(
        width targetWidth: Float,
        idleWidth targetIdle: Float = 120,
        processingWidth targetProcessing: Float,
        height: Float = 30.0,
        rows: Int = 9,
        spacing: Float = 2.75,
        gain: Float = 1.18
    ) -> DotScopeTuning {
        var outer = (height - Float(rows - 1) * spacing) * 0.5
        if outer < 3.0 && rows > 2 {
            outer += spacing
        }
        let maxCols = min(maxColumns, maxDots / max(rows, 1))
        let cols = max(11, min(maxCols, Int(floor((targetWidth - 2.0 * outer) / spacing)) + 1))
        let snappedWidth = Float(cols - 1) * spacing + 2.0 * outer
        var t = DotScopeTuning()
        t.columns = cols
        t.rows = rows
        t.spacing = spacing
        t.width = snappedWidth
        t.idleWidth = min(snappedWidth, max(height, targetIdle))
        t.processingWidth = min(snappedWidth, max(height, targetProcessing))
        t.height = height
        t.gain = gain
        return t
    }

    /// Full-width bar scope matching OpenCode iOS's `DictationScopeBar`:
    /// spans the entire capsule bar pixel-exact and softly fades around leading/trailing buttons.
    static func bar(
        leadingInset: Float = 0,
        trailingInset: Float = 0,
        fade: Float = 28.0,
        spacing: Float = 3.5
    ) -> DotScopeTuning {
        var t = DotScopeTuning()
        t.fitsBounds = true
        t.spacing = spacing
        t.width = 340.0
        t.idleWidth = 340.0
        t.processingWidth = 340.0
        t.height = 44.0
        t.columns = 96
        t.rows = 11
        t.leadingInset = max(0, leadingInset)
        t.trailingInset = max(0, trailingInset)
        t.windowFade = fade
        t.phosphor = 0.42
        t.transition = 0.30
        t.bounce = 0.15
        t.saturation = 1.0
        return t
    }

    /// Returns a copy whose grid is pixel-snapped to a real Metal drawable (`DotScopeGrid`).
    func fitted(pixelWidth: Int, pixelHeight: Int, scale rawScale: Float) -> DotScopeTuning {
        guard fitsBounds, pixelWidth > 8, pixelHeight > 8 else { return self }
        let scale = max(1.0, rawScale)
        let pxPitch = max(3.0, (spacing * scale).rounded())
        let pitch = pxPitch / scale
        let w = Float(pixelWidth) / scale
        let h = Float(pixelHeight) / scale

        let rawRows = min(13, min(Self.maxRows, max(5, Int(floor(Float(pixelHeight) / pxPitch)) - 1)))
        let oddRows = rawRows.isMultiple(of: 2) ? max(5, rawRows - 1) : rawRows
        let maxCols = min(Self.maxColumns, Self.maxDots / max(oddRows, 1))
        let cols = max(11, min(maxCols, Int(floor(Float(pixelWidth) / pxPitch)) - 1))

        var copy = self
        copy.spacing = pitch
        copy.width = w
        copy.idleWidth = w
        copy.processingWidth = w
        copy.height = h
        copy.columns = cols
        copy.rows = oddRows
        return copy
    }

    static let keyboard = DotScopeTuning.sized(width: 152, idleWidth: 122, processingWidth: 96, height: 30, rows: 9, spacing: 2.75)
    static let handoff = DotScopeTuning.bar(leadingInset: 0, trailingInset: 0, fade: 30.0, spacing: 3.5)
}

nonisolated struct DotScopePose: Equatable, Sendable {
    var width: Float
    var height: Float
    var activeSpan: Float
    var activeCenter: Float
    var leadingInset: Float
    var trailingInset: Float
    var opacity: Float
    var scale: Float
    var softness: Float
    var cool: Float
    var fail: Float
    var glow: Float
    var grid: Float
    var live: Float
}

nonisolated struct DotScopePalette: Equatable, Sendable {
    var base: SIMD3<Float>
    var core: SIMD3<Float>
    var plate: SIMD4<Float>
    var rim: SIMD4<Float>
    var shadow: SIMD4<Float>

    static func dark(pose: DotScopePose, saturation: Float = 1.0) -> DotScopePalette {
        palette(isDark: true, pose: pose, saturation: saturation)
    }

    static func light(pose: DotScopePose, saturation: Float = 1.0) -> DotScopePalette {
        palette(isDark: false, pose: pose, saturation: saturation)
    }

    /// Angkor Gold while recording (matching macOS `src/rune_hud.rs`), cooling to agent blue
    /// while processing, and coral on failure.
    static func palette(isDark: Bool, pose: DotScopePose, saturation: Float = 1.0) -> DotScopePalette {
        let you = isDark
            ? SIMD3<Float>(0.898, 0.663, 0.231)
            : SIMD3<Float>(0.76, 0.54, 0.14)
        let youCore = isDark
            ? SIMD3<Float>(1.00, 0.82, 0.40)
            : SIMD3<Float>(0.92, 0.70, 0.24)
        let agent = isDark
            ? SIMD3<Float>(0.70, 0.75, 0.84)
            : SIMD3<Float>(0.40, 0.47, 0.58)
        let agentCore = isDark
            ? SIMD3<Float>(0.92, 0.95, 1.00)
            : SIMD3<Float>(0.24, 0.31, 0.43)
        let coral = isDark
            ? SIMD3<Float>(1.00, 0.38, 0.31)
            : SIMD3<Float>(0.82, 0.24, 0.20)
        let coralCore = isDark
            ? SIMD3<Float>(1.00, 0.66, 0.60)
            : SIMD3<Float>(0.64, 0.14, 0.12)

        func mix3(_ a: SIMD3<Float>, _ b: SIMD3<Float>, _ t: Float) -> SIMD3<Float> {
            a + (b - a) * t
        }

        func sat(_ c: SIMD3<Float>, _ amount: Float) -> SIMD3<Float> {
            let luma = 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z
            let out = SIMD3<Float>(luma, luma, luma) + (c - SIMD3<Float>(luma, luma, luma)) * amount
            return SIMD3<Float>(
                min(1.0, max(0.0, out.x)),
                min(1.0, max(0.0, out.y)),
                min(1.0, max(0.0, out.z))
            )
        }

        let base = mix3(mix3(you, agent, pose.cool), coral, pose.fail)
        let core = mix3(mix3(youCore, agentCore, pose.cool), coralCore, pose.fail)

        return DotScopePalette(
            base: sat(base, saturation),
            core: sat(core, saturation),
            plate: isDark
                ? SIMD4<Float>(17.0 / 255.0, 18.0 / 255.0, 22.0 / 255.0, 0.92)
                : SIMD4<Float>(0.94, 0.95, 0.97, 0.92),
            rim: isDark
                ? SIMD4<Float>(1.0, 1.0, 1.0, 0.04)
                : SIMD4<Float>(0.0, 0.0, 0.0, 0.04),
            shadow: SIMD4<Float>(0.0, 0.0, 0.0, isDark ? 0.22 : 0.10)
        )
    }

    /// The keyboard strip's dots: Angkor Gold matching macOS (`src/rune_hud.rs`), cooling to agent blue
    /// while processing, and coral on failure. The strip draws no plate.
    static func strip(isDark: Bool, pose: DotScopePose, saturation: Float = 1.0) -> DotScopePalette {
        func mix3(_ a: SIMD3<Float>, _ b: SIMD3<Float>, _ t: Float) -> SIMD3<Float> { a + (b - a) * t }
        func sat(_ c: SIMD3<Float>) -> SIMD3<Float> {
            let l = SIMD3<Float>(repeating: 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z)
            return pointwiseMin(pointwiseMax(l + (c - l) * saturation, SIMD3<Float>(repeating: 0)), SIMD3<Float>(repeating: 1))
        }
        let clear = SIMD4<Float>(0, 0, 0, 0)
        let you = isDark
            ? SIMD3<Float>(0.898, 0.663, 0.231)
            : SIMD3<Float>(0.76, 0.54, 0.14)
        let youCore = isDark
            ? SIMD3<Float>(1.00, 0.82, 0.40)
            : SIMD3<Float>(0.92, 0.70, 0.24)
        let agent = isDark
            ? SIMD3<Float>(0.70, 0.78, 0.90)
            : SIMD3<Float>(0.40, 0.47, 0.58)
        let agentCore = isDark
            ? SIMD3<Float>(0.92, 0.95, 1.0)
            : SIMD3<Float>(0.24, 0.31, 0.43)
        let coral = isDark
            ? SIMD3<Float>(1.0, 0.38, 0.31)
            : SIMD3<Float>(0.82, 0.22, 0.18)
        let coralCore = isDark
            ? SIMD3<Float>(1.0, 0.66, 0.6)
            : SIMD3<Float>(0.64, 0.14, 0.12)
        return DotScopePalette(
            base: sat(mix3(mix3(you, agent, pose.cool), coral, pose.fail)),
            core: sat(mix3(mix3(youCore, agentCore, pose.cool), coralCore, pose.fail)),
            plate: clear, rim: clear, shadow: clear
        )
    }
}

// MARK: - Metal GPU Pipeline (`DotScopeView` & `DotSwipeCueView`)

enum DotScopePhase: Equatable, Sendable {
    case hidden
    case idle
    case starting
    case recording
    case processing
    case failed
}

private struct DotScopeMetalUniforms {
    var metrics0: SIMD4<Float>
    var metrics1: SIMD4<Float>
    var metrics2: SIMD4<Float>
    var state: SIMD4<Float>
    var window: SIMD4<Float>
    var base: SIMD4<Float>
    var core: SIMD4<Float>
    var plate: SIMD4<Float>
    var rim: SIMD4<Float>
    var shadow: SIMD4<Float>
    var look: SIMD4<Float>
}

/// How the dots are drawn: OpenCode iOS's bar look, or the keyboard strip's: the desktop HUD's
/// dots (`src/rune_hud.wgsl`) without their bloom, with a soft glow under the lit trace.
enum DotScopeLook: Equatable {
    case ios
    case strip

    /// The glow under the strip's trace, half as strong as it was first drawn.
    static let stripGlow: Float = 0.5

    var uniform: SIMD4<Float> {
        switch self {
        case .ios: SIMD4<Float>(0, 0, 0, 0)
        case .strip: SIMD4<Float>(1, Self.stripGlow, 0, 0)
        }
    }
}

struct DotSwipeCueMetalUniforms {
    var metrics: SIMD4<Float>
    var grid: SIMD4<Float>
    var base: SIMD4<Float>
    var core: SIMD4<Float>
}

@MainActor
final class DotScopeMetalPipeline {
    static let shared: DotScopeMetalPipeline? = DotScopeMetalPipeline()

    let device: MTLDevice
    let queue: MTLCommandQueue
    let scopePipeline: MTLRenderPipelineState

    private let vertexFunction: MTLFunction
    private let swipeFragmentFunction: MTLFunction?
    private var cachedSwipePipeline: MTLRenderPipelineState?
    private var didAttemptSwipePipeline = false

    /// Built on first use. Only the main app's home-indicator cue draws it, so
    /// the keyboard extension never compiles a second render pipeline.
    var swipePipeline: MTLRenderPipelineState? {
        if !didAttemptSwipePipeline {
            didAttemptSwipePipeline = true
            cachedSwipePipeline = makeSwipePipeline()
        }
        return cachedSwipePipeline
    }

    private init?() {
        guard let device = MTLCreateSystemDefaultDevice(),
              let queue = device.makeCommandQueue() else {
            return nil
        }
        let bundle = Bundle(for: DotScopeHostView.self)
        guard let library = (try? device.makeDefaultLibrary(bundle: bundle)) ?? device.makeDefaultLibrary(),
              let vertex = library.makeFunction(name: "dot_scope_vertex"),
              let scopeFragment = library.makeFunction(name: "dot_scope_fragment") else {
            return nil
        }

        let scopeDesc = MTLRenderPipelineDescriptor()
        scopeDesc.label = "SOOR DotScope"
        scopeDesc.vertexFunction = vertex
        scopeDesc.fragmentFunction = scopeFragment
        scopeDesc.colorAttachments[0].pixelFormat = .bgra8Unorm

        guard let scopePipeline = try? device.makeRenderPipelineState(descriptor: scopeDesc) else {
            return nil
        }

        self.device = device
        self.queue = queue
        self.scopePipeline = scopePipeline
        self.vertexFunction = vertex
        self.swipeFragmentFunction = library.makeFunction(name: "dot_swipe_cue_fragment")
    }

    private func makeSwipePipeline() -> MTLRenderPipelineState? {
        guard let swipeFragmentFunction = self.swipeFragmentFunction else { return nil }
        let desc = MTLRenderPipelineDescriptor()
        desc.label = "SOOR DotSwipeCue"
        desc.vertexFunction = vertexFunction
        desc.fragmentFunction = swipeFragmentFunction
        desc.colorAttachments[0].pixelFormat = .bgra8Unorm
        return try? device.makeRenderPipelineState(descriptor: desc)
    }
}

extension CAMetalLayer {
    /// Keeps the Metal Performance HUD (Settings › Developer › Graphics HUD) off Hex's dot
    /// layers. It draws inside a layer, at its top right: on the home well its frame-rate
    /// readout sat under the Dictate pill, which looked like a second label (TestFlight build
    /// 56, "UI bug"). A launch with `MTL_HUD_ENABLED=1`, as from Xcode, keeps it.
    func hidesDeveloperHUD() {
        guard ProcessInfo.processInfo.environment["MTL_HUD_ENABLED"] != "1" else { return }
        developerHUDProperties = ["mode": "disabled"]
    }
}

final class DisplayLinkProxy: NSObject {
    var tickHandler: ((CADisplayLink) -> Void)?

    @MainActor
    @objc func tick(_ link: CADisplayLink) {
        tickHandler?(link)
    }
}

// MARK: - `DotScopeView`

@MainActor
final class DotScopeHostView: UIView {
    override static var layerClass: AnyClass { CAMetalLayer.self }

    private let simulation: DotScopeSimulation
    private var requestedTuning: DotScopeTuning
    private var hasFittedInitialLayout = false
    private let dotBuffer: MTLBuffer?
    private let proxy = DisplayLinkProxy()
    private var displayLink: CADisplayLink?
    private var lastTargetTimestamp: CFTimeInterval?
    private var ringIndex = 0
    private var hasSeededSnapshot = false
    private var visibilityObservations: [NSKeyValueObservation] = []
    private var visibilityRefreshScheduled = false

    var phase: DotScopePhase = .hidden {
        didSet {
            guard phase != oldValue else { return }
            handlePhaseChange(from: oldValue, to: phase)
        }
    }

    var isDark = true {
        didSet {
            if isDark != oldValue {
                renderCurrentFrame()
            }
        }
    }

    var drawPlate = true {
        didSet {
            if drawPlate != oldValue {
                renderCurrentFrame()
            }
        }
    }

    var look: DotScopeLook = .ios {
        didSet {
            if look != oldValue {
                renderCurrentFrame()
            }
        }
    }

    var reduceMotion = false
    /// The view around the scope fades it in and out, so its own opacity spring stays at 1
    /// while shown and one fade, not two stacked, sets how it comes and goes.
    var hostFades = false
    var useDemoVoice = false
    var loudnessProvider: (() -> Float)?

    /// Exposed for unit tests to verify simulation continuity across live meter updates.
    var debugElapsedTime: Float { simulation.elapsedTime }
    var debugIsPaused: Bool { displayLink?.isPaused ?? true }
    var debugPose: DotScopePose { simulation.pose }

    private var metalLayer: CAMetalLayer {
        // swiftlint:disable:next force_cast
        layer as! CAMetalLayer
    }

    init(tuning: DotScopeTuning, maximumDrawableCount: Int = 3) {
        self.requestedTuning = tuning
        self.simulation = DotScopeSimulation(tuning: tuning)
        if let gpu = DotScopeMetalPipeline.shared {
            self.dotBuffer = gpu.device.makeBuffer(
                length: DotScopeTuning.maxDots * MemoryLayout<SIMD2<UInt16>>.stride * 3,
                options: .storageModeShared
            )
        } else {
            self.dotBuffer = nil
        }
        super.init(frame: .zero)

        isOpaque = false
        backgroundColor = .clear
        isUserInteractionEnabled = false

        if let gpu = DotScopeMetalPipeline.shared {
            metalLayer.device = gpu.device
            metalLayer.pixelFormat = .bgra8Unorm
            metalLayer.isOpaque = false
            metalLayer.framebufferOnly = true
            metalLayer.allowsNextDrawableTimeout = false
            metalLayer.hidesDeveloperHUD()
            metalLayer.maximumDrawableCount = max(2, min(3, maximumDrawableCount))
            metalLayer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        }

        proxy.tickHandler = { [weak self] link in
            self?.stepAndRender(timestamp: link.timestamp, targetTimestamp: link.targetTimestamp)
        }
    }

    /// Releases the display link and shrinks Metal drawables so keyboard extensions reclaim IOSurfaces.
    func tearDown() {
        displayLink?.invalidate()
        displayLink = nil
        visibilityObservations.removeAll()
        metalLayer.drawableSize = CGSize(width: 1, height: 1)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    /// True while inside a window and every ancestor layer has opacity > 0 and isn't hidden.
    /// Keeps rendering live pixels while fading out, and pauses cleanly once opacity reaches 0.
    var isEffectivelyVisible: Bool {
        guard window != nil else { return false }
        var current: UIView? = self
        while let view = current {
            if view.isHidden || view.layer.opacity <= 0.001 {
                return false
            }
            current = view.superview
        }
        return true
    }

    private func observeVisibility() {
        visibilityObservations.removeAll()
        var ancestor: UIView? = self
        while let view = ancestor {
            visibilityObservations.append(
                view.observe(\.isHidden, options: [.new]) { [weak self] _, _ in
                    Task { @MainActor [weak self] in
                        self?.updateAnimatingState()
                    }
                }
            )
            visibilityObservations.append(
                view.layer.observe(\.opacity, options: [.new]) { [weak self] _, _ in
                    Task { @MainActor [weak self] in
                        self?.updateAnimatingState()
                    }
                }
            )
            ancestor = view.superview
        }
    }

    func scheduleVisibilityRefresh() {
        guard !visibilityRefreshScheduled else { return }
        visibilityRefreshScheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.visibilityRefreshScheduled = false
            self.observeVisibility()
            self.updateAnimatingState()
        }
    }

    func updateTuning(_ tuning: DotScopeTuning) {
        guard requestedTuning != tuning else { return }
        requestedTuning = tuning
        applyEffectiveTuning(jumpLayout: !hasFittedInitialLayout)
        updateAnimatingState()
        if displayLink?.isPaused != false {
            renderCurrentFrame()
        }
    }

    private func applyEffectiveTuning(jumpLayout: Bool) {
        let scale = Float(max(1.0, traitCollection.displayScale))
        let pxW = Int((bounds.width * CGFloat(scale)).rounded())
        let pxH = Int((bounds.height * CGFloat(scale)).rounded())
        let effective = requestedTuning.fitted(pixelWidth: pxW, pixelHeight: pxH, scale: scale)
        simulation.tune(effective, jumpLayout: jumpLayout)
    }

    override func didMoveToSuperview() {
        super.didMoveToSuperview()
        observeVisibility()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil {
            observeVisibility()
            ensureDisplayLink()
            updateAnimatingState()
            renderCurrentFrame()
        } else {
            visibilityObservations.removeAll()
            displayLink?.invalidate()
            displayLink = nil
            lastTargetTimestamp = nil
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let scale = max(1.0, traitCollection.displayScale)
        metalLayer.contentsScale = scale
        let pixelSize = CGSize(width: (bounds.width * scale).rounded(), height: (bounds.height * scale).rounded())
        let sizeChanged = metalLayer.drawableSize != pixelSize
        if sizeChanged {
            metalLayer.drawableSize = pixelSize
        }
        if pixelSize.width > 8 && pixelSize.height > 8 {
            let isFirstFit = !hasFittedInitialLayout
            hasFittedInitialLayout = true
            // Jump inset springs ONLY on the very first fit from zero; subsequent layout passes glide smoothly.
            applyEffectiveTuning(jumpLayout: isFirstFit)
            if isFirstFit, phase == .idle {
                settleIdleImmediately()
            }
        }
        seedForSnapshotIfNeeded()
        updateAnimatingState()
        if sizeChanged || displayLink?.isPaused != false {
            renderCurrentFrame(withTransaction: sizeChanged && UIView.inheritedAnimationDuration > 0)
        }
    }

    private func ensureDisplayLink() {
        guard displayLink == nil else { return }
        let link = CADisplayLink(target: proxy, selector: #selector(DisplayLinkProxy.tick(_:)))
        if #available(iOS 15.0, *) {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        } else {
            link.preferredFramesPerSecond = 60
        }
        link.isPaused = true
        link.add(to: .main, forMode: .common)
        displayLink = link
    }

    /// The idle pre-roll only exists so previews and snapshots open on a
    /// settled scope. An app extension gets a tight memory budget and pays for
    /// every main-thread millisecond at launch, so it skips the pre-roll.
    private static var runsInAppExtension: Bool {
        Bundle.main.bundlePath.hasSuffix(".appex")
    }

    private func settleIdleImmediately() {
        guard !Self.runsInAppExtension else { return }
        for _ in 0..<42 {
            simulation.advance(
                dt: 1.0 / 60.0,
                stage: .idle,
                visible: true,
                loudness: -120.0,
                reduceMotion: reduceMotion
            )
        }
    }

    private func handlePhaseChange(from old: DotScopePhase, to next: DotScopePhase) {
        if old == .hidden, next != .hidden, simulation.settled {
            simulation.restart(reduceMotion: reduceMotion, shown: hostFades)
            if next == .idle {
                settleIdleImmediately()
            }
        }
        seedForSnapshotIfNeeded()
        updateAnimatingState()
        if displayLink?.isPaused != false {
            renderCurrentFrame()
        }
    }

    private func seedForSnapshotIfNeeded() {
        guard useDemoVoice, !hasSeededSnapshot, bounds.width > 8,
              !ProcessInfo.processInfo.arguments.contains(where: { $0.hasSuffix("-sequence") || $0.hasSuffix("-sequence-dark") })
        else { return }
        switch phase {
        case .hidden, .idle, .starting:
            return
        case .recording, .processing, .failed:
            break
        }
        hasSeededSnapshot = true
        let dt: Float = 1.0 / 60.0
        for _ in 0..<48 {
            simulation.advance(
                dt: dt,
                stage: .recording,
                visible: true,
                loudness: -27.5 + 5.0 * sin(simulation.elapsedTime * 21.0),
                reduceMotion: false
            )
        }
        if phase == .processing {
            for _ in 0..<28 {
                simulation.advance(
                    dt: dt,
                    stage: .processing,
                    visible: true,
                    loudness: -120.0,
                    reduceMotion: false
                )
            }
        }
    }

    private func updateAnimatingState() {
        let visible = isEffectivelyVisible
        let wantsFrames: Bool
        if !visible {
            wantsFrames = false
        } else {
            wantsFrames = switch phase {
            case .hidden:
                !simulation.settled
            case .idle:
                !simulation.isIdleSettled
            case .starting, .recording, .processing, .failed:
                true
            }
        }
        let targetPaused = !wantsFrames
        if displayLink?.isPaused != targetPaused {
            if !targetPaused {
                lastTargetTimestamp = nil
            }
            displayLink?.isPaused = targetPaused
        }
    }

    func stepAndRender(timestamp: CFTimeInterval, targetTimestamp: CFTimeInterval) {
        let dt: Float
        if let prevTarget = lastTargetTimestamp {
            dt = Float(min(0.05, max(1.0 / 240.0, targetTimestamp - prevTarget)))
        } else {
            dt = Float(min(0.05, max(1.0 / 240.0, targetTimestamp - timestamp)))
        }
        lastTargetTimestamp = targetTimestamp

        let (stage, visible, loudness) = simulationInputs()
        simulation.advance(
            dt: dt / Float(MotionDebug.slow),
            stage: stage,
            visible: visible,
            loudness: loudness,
            reduceMotion: reduceMotion
        )
        renderCurrentFrame()
        updateAnimatingState()
    }

    private func simulationInputs() -> (DotScopeStage, Bool, Float) {
        switch phase {
        case .hidden:
            return (.done, false, -120.0)
        case .idle:
            return (.idle, true, -120.0)
        case .starting:
            return (.starting, true, -120.0)
        case .recording:
            let liveDB = loudnessProvider?() ?? -62.0
            let effectiveDB: Float
            if useDemoVoice && liveDB <= -80.0 {
                effectiveDB = DotScopeSimulation.demoLoudness(at: simulation.elapsedTime) + 4.5
            } else {
                effectiveDB = liveDB
            }
            return (.recording, true, effectiveDB)
        case .processing:
            return (.processing, true, -120.0)
        case .failed:
            return (.failed, true, -120.0)
        }
    }

    private func renderCurrentFrame(withTransaction: Bool = false) {
        guard bounds.width > 1, bounds.height > 1,
              let gpu = DotScopeMetalPipeline.shared,
              let dotBuffer else {
            return
        }
        if metalLayer.presentsWithTransaction != withTransaction {
            metalLayer.presentsWithTransaction = withTransaction
        }
        guard let drawable = metalLayer.nextDrawable(),
              let commandBuffer = gpu.queue.makeCommandBuffer() else {
            return
        }

        let pose = simulation.pose
        let palette = switch look {
        case .ios: DotScopePalette.palette(isDark: isDark, pose: pose, saturation: simulation.tuning.saturation)
        case .strip: DotScopePalette.strip(isDark: isDark, pose: pose, saturation: simulation.tuning.saturation)
        }
        let scale = Float(max(1.0, metalLayer.contentsScale))
        let resX = Float(metalLayer.drawableSize.width)
        let resY = Float(metalLayer.drawableSize.height)
        let curveFlag: Float = simulation.tuning.fitsBounds ? 1.0 : 0.0

        var appearance = look.uniform
        // Reserve negative levels for idle and completion so the original wipe remains intact.
        appearance.z = (phase == .recording || phase == .processing) ? simulation.level : -1
        appearance.w = reduceMotion ? 0 : simulation.elapsedTime
        var uniforms = DotScopeMetalUniforms(
            metrics0: SIMD4<Float>(resX, resY, scale, simulation.tuning.spacing),
            metrics1: SIMD4<Float>(pose.width, pose.height, pose.opacity, pose.scale),
            metrics2: SIMD4<Float>(
                pose.softness,
                Float(simulation.columns),
                Float(simulation.rows),
                pose.height * 0.5
            ),
            state: SIMD4<Float>(pose.glow, pose.grid, pose.live, isDark ? 1.0 : 0.0),
            window: SIMD4<Float>(
                pose.leadingInset,
                pose.trailingInset,
                simulation.tuning.windowFade,
                curveFlag
            ),
            base: SIMD4<Float>(palette.base.x, palette.base.y, palette.base.z, drawPlate ? 1.0 : 0.0),
            core: SIMD4<Float>(palette.core.x, palette.core.y, palette.core.z, pose.cool),
            plate: palette.plate,
            rim: palette.rim,
            shadow: palette.shadow,
            look: appearance
        )

        let slotStride = DotScopeTuning.maxDots * MemoryLayout<SIMD2<UInt16>>.stride
        let slotOffset = ringIndex * slotStride
        ringIndex = (ringIndex + 1) % 3

        let packed = simulation.packedDots
        if !packed.isEmpty {
            let dst = dotBuffer.contents().advanced(by: slotOffset)
            packed.withUnsafeBytes { raw in
                if let baseAddr = raw.baseAddress {
                    memcpy(dst, baseAddr, min(slotStride, raw.count))
                }
            }
        }

        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = drawable.texture
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].storeAction = .store
        pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)

        if let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) {
            encoder.setRenderPipelineState(gpu.scopePipeline)
            encoder.setFragmentBytes(
                &uniforms,
                length: MemoryLayout<DotScopeMetalUniforms>.stride,
                index: 0
            )
            encoder.setFragmentBuffer(dotBuffer, offset: slotOffset, index: 1)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            encoder.endEncoding()
        }

        if withTransaction {
            commandBuffer.commit()
            commandBuffer.waitUntilScheduled()
            drawable.present()
        } else {
            commandBuffer.present(drawable)
            commandBuffer.commit()
        }
    }
}

struct DotScopeView: UIViewRepresentable {
    var phase: DotScopePhase
    var tuning: DotScopeTuning = .hud
    var drawPlate: Bool = true
    var demoVoice: Bool = ProcessInfo.processInfo.arguments.contains("--snap-state")
    var loudnessProvider: (() -> Float)? = nil

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var colorScheme

    func makeUIView(context: Context) -> DotScopeHostView {
        let view = DotScopeHostView(tuning: tuning)
        view.reduceMotion = reduceMotion
        view.isDark = colorScheme == .dark
        view.useDemoVoice = demoVoice
        view.loudnessProvider = loudnessProvider
        view.drawPlate = drawPlate
        view.phase = phase
        return view
    }

    func updateUIView(_ uiView: DotScopeHostView, context: Context) {
        uiView.reduceMotion = reduceMotion
        uiView.isDark = colorScheme == .dark
        uiView.useDemoVoice = demoVoice
        uiView.loudnessProvider = loudnessProvider
        uiView.updateTuning(tuning)
        uiView.drawPlate = drawPlate
        uiView.phase = phase
        uiView.scheduleVisibilityRefresh()
    }
}
