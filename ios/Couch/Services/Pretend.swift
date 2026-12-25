// `-pretend`, for the pictures GitHub's Macs take: made-up friends and answers (the same ones the
// computer app's test pictures use, scripts/pc-look.json), so nobody's real page is ever in them.

#if DEBUG
import Foundation

enum Pretend {
    static let on = ProcessInfo.processInfo.arguments.contains("-pretend")
    @MainActor private static var all: [String: Any]?

    @MainActor static func answer(_ path: String) async -> [String: Any]? {
        if all == nil, let u = URL(string: "https://raw.githubusercontent.com/xnite7/lumen/next/scripts/pc-look.json"),
           let (d, _) = try? await URLSession.shared.data(from: u) {
            all = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
        }
        let p = path.removingPercentEncoding ?? path
        return all?[p] as? [String: Any]
    }
}
#else
enum Pretend {
    static let on = false
    @MainActor static func answer(_ path: String) async -> [String: Any]? { nil }
}
#endif
