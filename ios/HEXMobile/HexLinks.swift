import SafariServices
import UIKit

/// SOOR's web pages for the iPhone app.
enum HexLinks {
    static let site = URL(string: "https://soor-web.vercel.app/")!
    // Point to the main site until dedicated /privacy and /support routes are live.
    static let privacyPolicy = site
    static let support = site
    /// Nil until SOOR has its own App Store listing ID; hides the Rate row while unset.
    static let appStoreReview: URL? = nil
}

/// Opens a web page in Safari inside SOOR (`SFSafariViewController`), over whatever is showing.
@MainActor
enum SafariSheet {
    static func present(_ url: URL) {
        let scene = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first { $0.activationState == .foregroundActive }
        guard var top = scene?.keyWindow?.rootViewController else { return }
        while let presented = top.presentedViewController, !presented.isBeingDismissed {
            top = presented
        }
        let controller = SFSafariViewController(url: url)
        controller.overrideUserInterfaceStyle = .dark
        top.present(controller, animated: true)
    }
}
