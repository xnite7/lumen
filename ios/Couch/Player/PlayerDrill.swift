// `-playerDrill`, for the runs on GitHub's Macs: the player opened and closed over and over, at every moment
// between "looking for it" and "playing", with its picture starting again just before it goes.

#if DEBUG
import Foundation
import UIKit

extension Playback {
    func drill() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        func rest(_ s: Double) async { try? await Task.sleep(for: .seconds(s)) }
        struct R: Decodable { let streams: [Stream] }
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207"),
              let r = try? await Net.json(URL(string: "https://midnite.club/demo/stream/movie/tt1254207.json")!, as: R.self, fresh: true), let s = r.streams.first
        else { say("nothing to try it with"); return }
        await rest(3)
        for i in 0..<36 {
            await play(film, stream: s, from: 40, asked: true)
            await rest(0.05 + Double(i % 18) * 0.14)
            guard let p = CouchMPVPlayer.current else { say("round \(i): no player"); await rest(1); continue }
            let on = p.moment.duration > 0
            if i >= 12 {
                // (away and back, or a turn of the screen: its picture starts again)
                _ = p.perform(NSSelectorFromString("didEnterBackground"))
                _ = p.perform(NSSelectorFromString("willEnterForeground"))
                await rest(Double(i % 4) * 0.03)
            }
            _ = p.perform(NSSelectorFromString("close"))
            say("round \(i): closed, \(on ? "playing" : "still opening")")
            await rest(1.1)
        }
        say("all good")
    }
}
#endif
