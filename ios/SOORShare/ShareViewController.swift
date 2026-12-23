import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Only receives text explicitly shared by the user. No account, relay or App Group needed.
final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        let items = extensionContext?.inputItems as? [NSExtensionItem] ?? []
        let fallback = items.compactMap { $0.attributedContentText?.string }.first ?? ""
        let providers = items.flatMap { $0.attachments ?? [] }
        guard let source = providers.first(where: {
            $0.hasItemConformingToTypeIdentifier(UTType.text.identifier)
        }) else {
            show(fallback)
            return
        }
        // ShareLink can supply public.text as Data, UIKit often supplies NSString.
        source.loadItem(forTypeIdentifier: UTType.text.identifier, options: nil) { [weak self] item, _ in
            let text: String
            switch item {
            case let string as String: text = string
            case let attributed as NSAttributedString: text = attributed.string
            case let bytes as Data: text = String(data: bytes, encoding: .utf8) ?? fallback
            default: text = fallback
            }
            Task { @MainActor [weak self] in self?.show(text) }
        }
    }

    private func show(_ text: String) {
        let editor = SharedTextEditor(text: text) { [weak self] in
            self?.extensionContext?.completeRequest(returningItems: nil)
        }
        let host = UIHostingController(rootView: editor)
        addChild(host)
        host.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            host.view.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor),
            host.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            host.view.trailingAnchor.constraint(equalTo: view.trailingAnchor)
        ])
        host.didMove(toParent: self)
    }
}

private struct SharedTextEditor: View {
    @State var text: String
    let close: () -> Void
    @State private var khmer = true
    @State private var original: String?
    @FocusState private var editing: Bool

    var body: some View {
        VStack(spacing: 16) {
            HStack {
                Text("SOOR").font(.headline)
                Button(khmer ? "EN" : "ខ្មែរ") { khmer.toggle() }
                Spacer()
                if editing {
                    Button(khmer ? "រួចរាល់" : "Done") { editing = false }
                } else {
                    Button(khmer ? "បិទ" : "Close", action: close)
                }
            }
            if text.isEmpty {
                Text(khmer ? "សូមជ្រើសអត្ថបទដើម្បីចែករំលែក។" : "Select text to share.")
            }
            TextEditor(text: $text)
                .focused($editing)
                .scrollContentBackground(.hidden)
                .padding(12)
                .background(HexTheme.layer01, in: RoundedRectangle(cornerRadius: 16))
            let cleaned = text.replacingOccurrences(of: "([ក-៓])[ \\t]+([។៕ៗ])", with: "$1$2", options: .regularExpression)
            if cleaned != text {
                Button(khmer ? "កែវណ្ណយុត្តិខ្មែរ" : "Fix Khmer punctuation") {
                    original = text
                    text = cleaned
                }
            } else if let original {
                Button(khmer ? "មិនធ្វើវិញ" : "Undo") {
                    text = original
                    self.original = nil
                }
            }
            Button {
                UIPasteboard.general.string = text
                close()
            } label: {
                Text(khmer ? "ចម្លង និងបិទ" : "Copy and close")
                    .fontWeight(.semibold)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .foregroundStyle(.black)
                    .background(HexTheme.angkorGold, in: Capsule())
            }
            .disabled(text.isEmpty)
        }
        .padding(20)
        .tint(HexTheme.accent)
    }
}
