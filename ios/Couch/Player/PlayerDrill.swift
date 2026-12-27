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
        // (nobody's signed in here: the demo's films, or nothing opens at all)
        if !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
        say("sources: \(Sources.shared.active.count)")
        await rest(3)
        var opened = 0, played = 0
        for i in 0..<36 {
            await play(film, stream: s, from: 40, asked: true)
            await rest(0.05 + Double(i % 18) * 0.14)
            guard let p = CouchMPVPlayer.current else { say("round \(i): no player"); await rest(1); continue }
            let on = p.moment.duration > 0
            opened += 1
            if on { played += 1 }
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
        // and once left alone, to see that it plays
        await play(film, stream: s, from: 40, asked: true)
        await rest(6)
        let a = CouchMPVPlayer.current?.moment
        await rest(6)
        let b = CouchMPVPlayer.current?.moment
        say("left alone: from \(Int(a?.pos ?? -1)) to \(Int(b?.pos ?? -1)) of \(Int(b?.duration ?? -1)) s")
        say("\(opened) of 36 opened, \(played) were playing when they closed")
    }

    /// `-playCheck`: one film left to play (a short one from couch's own repo, then the demo's), with what mpv says about it
    func playCheck() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        struct R: Decodable { let streams: [Stream] }
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207") else { say("no film page"); return }
        if !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
        let mine = try? JSONDecoder().decode(R.self, from: Data(#"{"streams":[{"name":"test","title":"test","url":"https://raw.githubusercontent.com/xnite7/lumen/next/scripts/pc-look.mp4"}]}"#.utf8))
        let demo = try? await Net.json(URL(string: "https://midnite.club/demo/stream/movie/tt1254207.json")!, as: R.self, fresh: true)
        for (name, s) in [("short", mine?.streams.first), ("demo", demo?.streams.first)] {
            guard let s else { say("\(name): no stream"); continue }
            let t0 = Date()
            await play(film, stream: s, from: 0, asked: true)
            for _ in 0..<20 {
                try? await Task.sleep(for: .seconds(2.5))
                let m = CouchMPVPlayer.current?.moment
                say(String(format: "%@ after %.0f s: at %.1f of %.0f, %@", name, Date().timeIntervalSince(t0), m?.pos ?? -1, m?.duration ?? -1, m?.buffering == true ? "loading" : "not loading"))
                if (m?.pos ?? 0) > 4 { break }
            }
            _ = CouchMPVPlayer.current?.perform(NSSelectorFromString("close"))
            try? await Task.sleep(for: .seconds(1.5))
        }
        say("play check over")
    }

    /// `-tracks`: the short one, with subtitles as a source would give them (one of them has nothing in it), and the panel open
    func tracksCheck() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        struct R: Decodable { let streams: [Stream] }
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207"),
              let s = try? JSONDecoder().decode(R.self, from: Data(#"{"streams":[{"name":"test","title":"test","url":"https://raw.githubusercontent.com/xnite7/lumen/next/scripts/pc-look.mp4"}]}"#.utf8)).streams.first
        else { say("no film page"); return }
        if !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
        await play(film, stream: s, from: 0, asked: true)
        for _ in 0..<200 {
            try? await Task.sleep(for: .milliseconds(100))
            if let p = CouchMPVPlayer.current, p.moment.pos > 1.2 { break }
        }
        _ = CouchMPVPlayer.current?.perform(NSSelectorFromString("togglePause"))
        try? await Task.sleep(for: .seconds(14))
        say("on the list: \(CouchMPVPlayer.current?.checkTracks() ?? "no player")")
        _ = CouchMPVPlayer.current?.perform(NSSelectorFromString("tracksTapped"))
        try? await Task.sleep(for: .seconds(8))
        say("with the panel open: \(CouchMPVPlayer.current?.checkTracks() ?? "no player")")
    }

    /// `-card`: a source's "not ready" clip where a film should be (six seconds of a ten minute one), then the demo's real one
    func cardCheck() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        struct R: Decodable { let streams: [Stream] }
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207"),
              let s = try? JSONDecoder().decode(R.self, from: Data(#"{"streams":[{"name":"test","title":"test","url":"https://raw.githubusercontent.com/xnite7/lumen/next/scripts/pc-look.mp4"}]}"#.utf8)).streams.first
        else { say("no film page"); return }
        if !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
        say("the title says \(Int(film.seconds)) s")
        await play(film, stream: s, from: 120, asked: true)
        for _ in 0..<16 {
            try? await Task.sleep(for: .seconds(2))
            let m = CouchMPVPlayer.current?.moment
            say(String(format: "at %.1f of %.0f, %@", m?.pos ?? -1, m?.duration ?? -1, stream?.url?.hasSuffix("pc-look.mp4") == true ? "the clip" : "another one"))
        }
        say("card check over")
    }

    /// `-moments`: the short one, stopped while what friends left is up, then the panel you leave one from
    func momentsCheck() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        struct R: Decodable { let streams: [Stream] }
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207"),
              let s = try? JSONDecoder().decode(R.self, from: Data(#"{"streams":[{"name":"test","title":"test","url":"https://raw.githubusercontent.com/xnite7/lumen/next/scripts/pc-look.mp4"}]}"#.utf8)).streams.first
        else { say("no film page"); return }
        if !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
        await play(film, stream: s, from: 0, asked: true)
        for _ in 0..<200 {
            try? await Task.sleep(for: .milliseconds(100))
            if let p = CouchMPVPlayer.current, p.moment.pos > 3.2 { break }
        }
        let at = CouchMPVPlayer.current?.moment.pos ?? -1
        _ = CouchMPVPlayer.current?.perform(NSSelectorFromString("togglePause"))
        say("stopped at \(at), moments: \(Moments.shared.list.count)")
        try? await Task.sleep(for: .seconds(22))
        _ = CouchMPVPlayer.current?.perform(NSSelectorFromString("momentTapped"))
        say("the panel")
    }
}
#endif
