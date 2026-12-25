// `-pretend`, for the pictures GitHub's Macs take: made-up friends and answers (the same ones the
// computer app's test pictures use, scripts/pc-look.json), so nobody's real page is ever in them.

#if DEBUG
import Foundation

enum Pretend {
    static let on = ProcessInfo.processInfo.arguments.contains("-pretend")
    @MainActor private static var all: [String: Any]?
    /// a check is running
    @MainActor static var checking = false
    /// a run on GitHub's Macs: nobody's there to answer "would like to send you notifications"
    static let run = ["-demo", "-pretend"].contains { ProcessInfo.processInfo.arguments.contains($0) }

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
    static let run = false
    @MainActor static func answer(_ path: String) async -> [String: Any]? { nil }
}
#endif
