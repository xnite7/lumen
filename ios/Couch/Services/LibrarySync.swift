// The same library on every device. My List, where you stopped and what
// you've watched are kept on the couch server as one record per title; this
// sends what changed here (a couple of seconds after it changes) and fetches
// what changed elsewhere: at launch, when the app comes forward, and within
// seconds of another device changing something (the devices' check-in says
// when the library has moved on). The newer edit of a title wins.

import Foundation

@MainActor
final class LibrarySync {
    static let shared = LibrarySync()

    private var cursor = 0
    private var account: String?
    /// each title's record as last received (fields this app doesn't use are kept and sent back untouched)
    private var raw: [String: [String: Any]] = [:]
    private var running = false
    private var again = false
    private var waiting: Task<Void, Never>?

    private var file: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("sync.json")
    }

    private init() {
        guard let d = try? Data(contentsOf: file), let v = try? JSONSerialization.jsonObject(with: d) as? [String: Any] else { return }
        cursor = v["cursor"] as? Int ?? 0
        account = v["for"] as? String
        raw = v["raw"] as? [String: [String: Any]] ?? [:]
    }

    private func keep() {
        let v: [String: Any] = ["cursor": cursor, "for": account ?? "", "raw": raw]
        if let d = try? JSONSerialization.data(withJSONObject: v) { try? d.write(to: file, options: .atomic) }
    }

    /// Something changed here: send it shortly (a burst of changes goes as one).
    func changed() {
        waiting?.cancel()
        waiting = Task {
            try? await Task.sleep(for: .seconds(2))
            if !Task.isCancelled { await run() }
        }
    }

    /// The server's change count, from the devices' check-in: behind? fetch now.
    func heard(_ seq: Int) {
        if seq != cursor, !running { Task { await run() } }
    }

    func run() async {
        guard let me = Account.shared.personId else { return }
        if running {
            again = true
            return
        }
        running = true
        defer {
            running = false
            if again {
                again = false
                changed()
            }
        }
        if account != me {
            // someone else signed in: their library, from the start
            account = me
            cursor = 0
            raw = [:]
            Library.shared.resend()
            SyncExtras.shared.resend()
        }
        for _ in 0..<40 {
            let titles = Library.shared.outgoing(raw: raw, limit: 150)
            // (your lists, clips and what you watched ride along)
            let more = SyncExtras.shared.outgoing(limit: 40)
            let out = titles + more
            guard let tok = await Account.shared.token() else { return }
            var r = URLRequest(url: URL(string: crewURL + "/v1/me/lib")!)
            r.httpMethod = "POST"
            r.timeoutInterval = 20
            r.cachePolicy = .reloadIgnoringLocalCacheData
            r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: ["since": cursor, "items": out.map { ["id": $0.id, "m": $0.m, "d": $0.d] }])
            guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
                  let v = try? JSONSerialization.jsonObject(with: d) as? [String: Any], account == Account.shared.personId else { return }
            for it in titles { raw[it.id] = it.d }
            Library.shared.sent(titles)
            SyncExtras.shared.sent(more)
            let got: [(id: String, m: Int, d: [String: Any])] = ((v["items"] as? [[String: Any]]) ?? []).compactMap { it in
                guard let id = it["id"] as? String, let m = (it["m"] as? NSNumber)?.intValue, let rec = it["d"] as? [String: Any],
                      SyncExtras.handles(id) || rec["_id"] as? String == id else { return nil }
                return (id, m, rec)
            }
            let theirs = got.filter { !SyncExtras.handles($0.id) }
            for it in theirs { raw[it.id] = it.d }
            Library.shared.take(theirs)
            SyncExtras.shared.take(got.filter { SyncExtras.handles($0.id) })
            cursor = (v["now"] as? NSNumber)?.intValue ?? cursor
            keep()
            if titles.count < 150, more.count < 40, v["more"] as? Bool != true { break }
        }
    }
}
