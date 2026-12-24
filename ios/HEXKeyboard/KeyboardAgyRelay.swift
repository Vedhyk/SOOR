import Foundation

/// Keyboard-extension adapter connecting `KeyboardWebCapture` PCM output to `AgyRelayBridge`.
/// Converts incoming float32/int16 buffers to 16 kHz mono 16-bit signed LE PCM (`ANTIGRAVITY_MIC` format).
/// Only activates when the user has selected `.agyCli`, paired their desktop, and granted Full Access.
@MainActor
final class KeyboardAgyRelay {
    static let shared = KeyboardAgyRelay()

    let bridge: AgyRelayBridge
    private let targetSampleRate: Double = 16_000

    init(bridge: AgyRelayBridge = AgyRelayBridge()) {
        self.bridge = bridge
    }

    /// True when the keyboard should route dictation through the paired desktop AGY CLI.
    func shouldUseRelay(hasFullAccess: Bool) -> Bool {
        hasFullAccess && AgyRelaySettings().keyboardRelayEnabled
            && bridge.selectedEngine == .agyCli
            && bridge.isPaired
    }

    func prepareConnectionIfNeeded(hasFullAccess: Bool) {
        guard shouldUseRelay(hasFullAccess: hasFullAccess), !bridge.isConnected else { return }
        bridge.connect()
    }

    func begin(lang: String = "km", style: String? = nil) {
        bridge.startDictation(lang: lang, style: style)
    }

    /// Downsamples/converts float32 mono PCM from `KeyboardWebCapture` to 16 kHz s16le mono PCM
    /// and forwards bounded chunks (`<= 64 KB`) to the relay.
    func sendFloatSamples(_ data: Data, sampleRate: Double) {
        guard !data.isEmpty, sampleRate > 0 else { return }
        let inputCount = data.count / MemoryLayout<Float>.size
        guard inputCount > 0 else { return }

        let pcm = data.withUnsafeBytes { raw -> Data in
            let floats = raw.bindMemory(to: Float.self)
            let ratio = sampleRate / targetSampleRate
            let outCount = max(1, Int((Double(inputCount) / ratio).rounded(.down)))
            var out = Data(count: outCount * 2)
            out.withUnsafeMutableBytes { dest in
                guard let base = dest.baseAddress else { return }
                for i in 0..<outCount {
                    let srcIndex = min(inputCount - 1, Int(Double(i) * ratio))
                    let clamped = max(-1.0, min(1.0, floats[srcIndex]))
                    let sample = Int16((clamped * Float(Int16.max)).rounded()).littleEndian
                    base.storeBytes(of: sample, toByteOffset: i * 2, as: Int16.self)
                }
            }
            return out
        }

        let maxFrame = 64 * 1024
        var offset = 0
        while offset < pcm.count {
            let end = min(pcm.count, offset + maxFrame)
            bridge.sendPCMFrame(pcm[offset..<end])
            offset = end
        }
    }

    func finish() {
        bridge.stopDictation()
    }

    func cancel() {
        bridge.cancelDictation()
    }
}
