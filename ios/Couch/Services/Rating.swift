// Asking for a rating, Apple's way: its own sheet (stars, right there), at
// a good moment. That's after you've finished a few things, just after the
// player closes, never mid-film, and not again for months. iOS itself also
// limits how often the sheet may show (three times a year at most).

import StoreKit
import UIKit

@MainActor
enum Rating {
    private static let d = UserDefaults.standard

    /// something was watched to the end
    static func finishedOne() {
        let n = d.integer(forKey: "rating.finished") + 1
        d.set(n, forKey: "rating.finished")
        let last = d.object(forKey: "rating.asked") as? Date ?? .distantPast
        // the third finish, then every tenth after; four months apart at least
        guard n == 3 || (n > 3 && n % 10 == 0), Date().timeIntervalSince(last) > 120 * 86400 else { return }
        Task {
            // (once the player has gone and the page behind has settled)
            try? await Task.sleep(for: .seconds(1.6))
            guard !Playback.shared.isOpen,
                  let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first(where: { $0.activationState == .foregroundActive }) else { return }
            d.set(Date(), forKey: "rating.asked")
            AppStore.requestReview(in: scene)
        }
    }
}
