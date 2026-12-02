// "couch" in the share sheet. Share a link to a film or a show (IMDb,
// Netflix, anything with the title on its page) and couch opens on that
// title. An IMDb link carries the title's id; for anything else couch reads
// the page's name and looks it up.

import UIKit
import UniformTypeIdentifiers

final class ShareViewController: UIViewController {
    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        Task { @MainActor in
            let link = await shared()
            if let link, let go = Self.couchLink(for: link) { open(go) }
            extensionContext?.completeRequest(returningItems: nil)
        }
    }

    /// the web address (or text with one in it) that was shared
    private func shared() async -> URL? {
        let providers = (extensionContext?.inputItems as? [NSExtensionItem])?.flatMap { $0.attachments ?? [] } ?? []
        for p in providers where p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let u = try? await p.loadItem(forTypeIdentifier: UTType.url.identifier) as? URL { return u }
        }
        for p in providers where p.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
            if let t = try? await p.loadItem(forTypeIdentifier: UTType.plainText.identifier) as? String,
               let m = t.range(of: #"https?://\S+"#, options: .regularExpression), let u = URL(string: String(t[m])) { return u }
        }
        return nil
    }

    /// an IMDb link names the title outright; any other page is handed to the app to look up
    static func couchLink(for u: URL) -> URL? {
        if let r = u.absoluteString.range(of: #"tt\d{6,10}"#, options: .regularExpression) {
            return URL(string: "couch://find?id=\(u.absoluteString[r])")
        }
        var c = URLComponents()
        c.scheme = "couch"
        c.host = "find"
        c.queryItems = [URLQueryItem(name: "u", value: u.absoluteString)]
        return c.url
    }

    /// (an extension can't open another app directly; the app it's shown over can, so the ask goes up to it)
    private func open(_ url: URL) {
        var r: UIResponder? = self
        while let now = r {
            if let app = now as? UIApplication {
                app.open(url)
                return
            }
            r = now.next
        }
    }
}
