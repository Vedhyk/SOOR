import AVFoundation
import SwiftUI

/// Full-screen QR scanner sheet for pairing iPhone with a SOOR desktop via `soor://pair`
/// or a direct `wss://.../v1/relay` URL. Uses built-in `AVCaptureSession` with zero
/// external dependencies.
struct SoorQRScannerView: View {
    let onCode: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var cameraError: String?

    var body: some View {
        NavigationStack {
            ZStack {
                HexTheme.bgDeep.ignoresSafeArea()

                if let cameraError {
                    VStack(spacing: 12) {
                        Image(systemName: "camera.fill")
                            .font(.largeTitle)
                            .foregroundStyle(HexTheme.textMuted)
                        Text(cameraError)
                            .font(.soor(.subheadline, size: 15))
                            .foregroundStyle(HexTheme.textMuted)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 28)
                    }
                } else {
                    QRCameraPreview(
                        onCode: { code in
                            onCode(code)
                            dismiss()
                        },
                        onError: { message in
                            cameraError = message
                        }
                    )
                    .ignoresSafeArea()

                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .stroke(HexTheme.angkorGold, lineWidth: 2.5)
                        .frame(width: 240, height: 240)
                        .shadow(color: HexTheme.obsidianInk.opacity(0.6), radius: 12)
                        .allowsHitTesting(false)

                    VStack {
                        Spacer()
                        Text("Point the camera at the pairing QR code on your computer.")
                            .font(.soor(.footnote, size: 13).weight(.medium))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 10)
                            .background(HexTheme.obsidianInk.opacity(0.8), in: Capsule())
                            .padding(.bottom, 32)
                    }
                }
            }
            .navigationTitle("Scan pairing QR")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                        .foregroundStyle(HexTheme.accent)
                }
            }
        }
    }
}

private struct QRCameraPreview: UIViewControllerRepresentable {
    let onCode: (String) -> Void
    let onError: (String) -> Void

    func makeUIViewController(context: Context) -> QRCameraController {
        let controller = QRCameraController()
        controller.onCode = onCode
        controller.onError = onError
        return controller
    }

    func updateUIViewController(_ uiViewController: QRCameraController, context: Context) {}
}

private final class QRCameraController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var onCode: ((String) -> Void)?
    var onError: ((String) -> Void)?

    private let session = AVCaptureSession()
    private let sessionQueue = DispatchQueue(label: "soor.qr.scanner")
    private var previewLayer: AVCaptureVideoPreviewLayer?
    private var didDeliverCode = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        checkPermissionAndConfigure()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer?.frame = view.bounds
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        let session = self.session
        sessionQueue.async {
            guard !session.isRunning, !session.inputs.isEmpty else { return }
            session.startRunning()
        }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        let session = self.session
        sessionQueue.async {
            guard session.isRunning else { return }
            session.stopRunning()
        }
    }

    private func checkPermissionAndConfigure() {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            configureSession()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { [weak self] granted in
                DispatchQueue.main.async {
                    if granted {
                        self?.configureSession()
                    } else {
                        self?.onError?(String(localized: "Camera access is off. Allow camera access in Settings or paste the pairing link instead.", bundle: InterfaceLanguage.bundle))
                    }
                }
            }
        default:
            onError?(String(localized: "Camera access is off. Allow camera access in Settings or paste the pairing link instead.", bundle: InterfaceLanguage.bundle))
        }
    }

    private func configureSession() {
        guard let device = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device),
              session.canAddInput(input) else {
            onError?(String(localized: "Camera is unavailable on this device. Paste the pairing link instead.", bundle: InterfaceLanguage.bundle))
            return
        }

        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else {
            onError?(String(localized: "QR scanning is unavailable on this device. Paste the pairing link instead.", bundle: InterfaceLanguage.bundle))
            return
        }

        session.beginConfiguration()
        session.addInput(input)
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]
        session.commitConfiguration()

        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = view.bounds
        view.layer.insertSublayer(layer, at: 0)
        previewLayer = layer

        let captureSession = self.session
        sessionQueue.async {
            captureSession.startRunning()
        }
    }

    nonisolated func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput metadataObjects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        guard let readable = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
              readable.type == .qr,
              let value = readable.stringValue,
              !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            return
        }
        Task { @MainActor [weak self] in
            self?.handleScannedCode(value)
        }
    }

    private func handleScannedCode(_ value: String) {
        guard !didDeliverCode else { return }
        didDeliverCode = true
        let session = self.session
        sessionQueue.async {
            session.stopRunning()
        }
        onCode?(value)
    }
}
