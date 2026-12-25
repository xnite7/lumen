// Notifications: a banner when someone asks to be your friend, when a watch
// party is called, when a friend whose bell you switched on sits down to
// watch something (those three come from the couch server), and when a new
// episode of a show you follow is out (worked out on the phone, no server).
// Each kind has its own switch in Settings.

import Foundation
import Observation
import UIKit
import UserNotifications

@MainActor @Observable
final class Notes: NSObject, UNUserNotificationCenterDelegate {
    static let shared = Notes()

    enum Kind: String, CaseIterable { case friends, parties, watching, game }

    /// what iOS says: nil = not asked yet
    private(set) var allowed: Bool?
    /// which kinds the server sends (all on until switched off)
    private(set) var kinds: [String: Bool] = [:]
    /// whose bells are on
    private(set) var bells: Set<String> = []
    /// new episodes (scheduled on the phone)
    var episodes: Bool = UserDefaults.standard.object(forKey: "notes.episodes") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(episodes, forKey: "notes.episodes")
            Task { await planEpisodes() }
        }
    }
    private var token: String? = UserDefaults.standard.string(forKey: "notes.token")
    private var sentFor: String?

    func on(_ k: Kind) -> Bool { kinds[k.rawValue] ?? true }

    private func call(_ method: String, _ path: String, _ body: [String: Any]? = nil) async -> (ok: Bool, v: [String: Any]) {
        guard Account.shared.isPerson, let tok = await Account.shared.token() else { return (false, [:]) }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.timeoutInterval = 12
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, res) = try? await Net.session.data(for: r) else { return (false, [:]) }
        return ((res as? HTTPURLResponse)?.statusCode == 200, ((try? JSONSerialization.jsonObject(with: d)) as? [String: Any]) ?? [:])
    }

    /// At launch and whenever who's signed in changes.
    func start() async {
        UNUserNotificationCenter.current().delegate = self
        // the buttons under each kind of banner (press and hold it, or pull it down)
        func act(_ id: String, _ title: String, open: Bool = false, bad: Bool = false) -> UNNotificationAction {
            var o: UNNotificationActionOptions = []
            if open { o.insert(.foreground) }
            if bad { o.insert(.destructive) }
            return UNNotificationAction(identifier: id, title: title, options: o)
        }
        UNUserNotificationCenter.current().setNotificationCategories([
            UNNotificationCategory(identifier: "FRIEND_ASK", actions: [act("ACCEPT", "Accept"), act("LATER", "Not now")], intentIdentifiers: []),
            UNNotificationCategory(identifier: "WATCHING", actions: [act("JOIN", "Join them", open: true), act("OPEN", "See the title", open: true)], intentIdentifiers: []),
            UNNotificationCategory(identifier: "PARTY", actions: [act("IN", "I'm in"), act("OUT", "Can't make it")], intentIdentifiers: []),
            UNNotificationCategory(identifier: "EPISODE", actions: [act("PLAY", "Play", open: true), act("OPEN", "See the show", open: true)], intentIdentifiers: []),
        ])
        let s = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        allowed = s == .notDetermined ? nil : (s == .authorized || s == .provisional || s == .ephemeral)
        if allowed == true { UIApplication.shared.registerForRemoteNotifications() }
        await sync()
        await planEpisodes()
    }

    /// Ask iOS (once; after that it's the Settings app's call).
    @discardableResult func ask() async -> Bool {
        if allowed == nil {
            if Pretend.run { return false }
            allowed = (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])) ?? false
        }
        if allowed == true {
            UIApplication.shared.registerForRemoteNotifications()
            await planEpisodes()
        }
        return allowed == true
    }

    /// iOS handed over this phone's address for pushes.
    func got(token data: Data) {
        let t = data.map { String(format: "%02x", $0) }.joined()
        if t != token {
            token = t
            UserDefaults.standard.set(t, forKey: "notes.token")
            sentFor = nil
        }
        Task { await sync() }
    }

    /// The server's copy: this phone's token goes up (once per account), the switches and bells come down.
    private func sync() async {
        guard let me = Account.shared.personId else {
            sentFor = nil
            bells = []
            return
        }
        var r: (ok: Bool, v: [String: Any])
        if let token, allowed == true, sentFor != me {
            r = await call("PUT", "/v1/me/push", ["token": token])
            if r.ok { sentFor = me }
        } else {
            r = await call("GET", "/v1/me/push")
        }
        guard r.ok else { return }
        // (while a Focus holds some back, the server's copy isn't your own settings: keep what's here)
        if held.isEmpty, let k = r.v["kinds"] as? [String: Bool] { kinds = k } else if let k = UserDefaults.standard.dictionary(forKey: "notes.kinds") as? [String: Bool] { kinds = k }
        if let b = r.v["bells"] as? [String] { bells = Set(b) }
    }

    func set(_ k: Kind, _ on: Bool) {
        kinds[k.rawValue] = on
        UserDefaults.standard.set(kinds, forKey: "notes.kinds")
        Task {
            if on { await ask() }
            await send()
        }
    }

    /// what a Focus is holding back for now (your own switches stay as you set them)
    private(set) var held: Set<String> = Set(UserDefaults.standard.stringArray(forKey: "notes.held") ?? [])

    /// A Focus came on or went off (see FocusFilter): these kinds of banner wait until it's over.
    func hold(_ kinds: Set<Kind>) async {
        let now = Set(kinds.map(\.rawValue))
        guard now != held else { return }
        held = now
        UserDefaults.standard.set(Array(now), forKey: "notes.held")
        await send()
    }

    /// The server sends a kind only if its switch is on and no Focus is holding it.
    private func send() async {
        var all: [String: Bool] = [:]
        for x in Kind.allCases { all[x.rawValue] = on(x) && !held.contains(x.rawValue) }
        var body: [String: Any] = ["kinds": all]
        if let token, allowed == true { body["token"] = token }
        _ = await call("PUT", "/v1/me/push", body)
    }

    /// Tell me when this person watches something.
    func bell(_ person: CrewPerson, _ on: Bool) async {
        if on, !(await ask()) {
            HUD.show("bell.slash", "Notifications are off for couch in the Settings app")
            return
        }
        let r = await call("PUT", "/v1/me/bell", ["id": person.id, "on": on])
        guard r.ok else {
            HUD.show("bell.slash", r.v["error"] as? String ?? "couldn't save that")
            return
        }
        if on { bells.insert(person.id) } else { bells.remove(person.id) }
        if on, !self.on(.watching) { set(.watching, true) }
        HUD.show(on ? "bell.fill" : "bell.slash", on ? "You'll hear when \(person.name) watches something" : "Bell off for \(person.name)")
    }

    /// New episodes of what you follow: one banner each, the day it's out.
    func planEpisodes() async {
        let c = UNUserNotificationCenter.current()
        let old = await c.pendingNotificationRequests().map(\.identifier).filter { $0.hasPrefix("ep-") }
        c.removePendingNotificationRequests(withIdentifiers: old)
        guard episodes, allowed == true else { return }
        await ComingUp.shared.refresh()
        let cal = Calendar.current
        for u in ComingUp.shared.items.filter({ $0.date > .now }).prefix(40) {
            // (a date with no time of day: mid-morning, not midnight)
            var at = u.date
            let h = cal.component(.hour, from: at)
            if h < 9, let nine = cal.date(bySettingHour: 9, minute: 0, second: 0, of: at) { at = nine }
            guard at > Date() else { continue }
            let n = UNMutableNotificationContent()
            n.title = u.show.name
            n.body = "\(u.episode.code) is out" + (u.episode.label.isEmpty ? "" : ": \(u.episode.label)")
            n.sound = .default
            n.threadIdentifier = "episodes"
            n.categoryIdentifier = "EPISODE"
            n.userInfo = ["url": "couch://title/series/\(u.show.id)", "watch": "couch://watch/series/\(u.show.id)"]
            // (the show's poster on the banner, when it's already on the phone)
            let poster = Shared.folder.appendingPathComponent("w-\(u.show.id.replacingOccurrences(of: ":", with: "_")).jpg")
            let copy = FileManager.default.temporaryDirectory.appendingPathComponent("ep-\(u.episode.id.replacingOccurrences(of: ":", with: "_")).jpg")
            if FileManager.default.fileExists(atPath: poster.path), (try? FileManager.default.copyItem(at: poster, to: copy)) != nil,
               let a = try? UNNotificationAttachment(identifier: "poster", url: copy) { n.attachments = [a] }
            let when = cal.dateComponents([.year, .month, .day, .hour, .minute], from: at)
            try? await c.add(UNNotificationRequest(identifier: "ep-\(u.episode.id)", content: n, trigger: UNCalendarNotificationTrigger(dateMatching: when, repeats: false)))
        }
    }

    // MARK: UNUserNotificationCenterDelegate

    // (both with a completion handler, not `async`: the async kind finishes on a background thread, and iOS
    // stops the app for that, "Call must be made on main thread", when a tapped notification opens it)

    /// (with the app open, a banner still shows; unless a Focus is holding that kind back: then it waits in the list, silently)
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void) {
        let held = Set(UserDefaults.standard.stringArray(forKey: "notes.held") ?? [])
        let how: UNNotificationPresentationOptions = held.contains(notification.request.content.threadIdentifier) ? [.list] : [.banner, .sound, .list]
        DispatchQueue.main.async { done(how) }
    }

    /// tapped, or one of its buttons pressed
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler done: @escaping () -> Void) {
        let info = response.notification.request.content.userInfo
        let link = info["url"] as? String
        let watch = info["watch"] as? String
        let from = info["from"] as? String
        let fromName = info["fromName"] as? String
        let party = info["party"] as? String
        let thread = response.notification.request.content.threadIdentifier
        let action = response.actionIdentifier
        DispatchQueue.main.async {
            defer { done() }
            MainActor.assumeIsolated {
                switch action {
                case "ACCEPT":
                    if let from { Task { await Friends.shared.accept(id: from) } }
                case "LATER":
                    break
                case "IN", "OUT":
                    if let party { Task { await Crew.shared.rsvp(id: party, action == "IN") } }
                case "JOIN":
                    // ask to sit on their couch (they still have to let you in)
                    if let from { Together.shared.ask(CrewMember(id: from, name: fromName ?? "them", avatar: nil, title: nil, episode: nil, metaId: nil, type: nil, background: nil, paused: false, pos: 0, duration: 0)) }
                case "PLAY":
                    if let u = (watch ?? link).flatMap(URL.init(string:)) { Router.shared.handle(u) }
                default:
                    // the banner itself (or "see the title"): where it points
                    if let link, let u = URL(string: link) {
                        Router.shared.handle(u)
                    } else if thread == "friends" || thread == "parties" {
                        Router.shared.tab = .home
                        Router.shared.home.append(Page.notifications)
                    }
                }
            }
        }
    }
}

/// (SwiftUI apps get the push token through an app delegate)
final class CouchDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        Task { @MainActor in Notes.shared.got(token: deviceToken) }
    }
    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {}
    /// iOS woke couch for downloads that finished while it was away
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String, completionHandler: @escaping () -> Void) {
        Downloads.shared.wake = completionHandler
    }

    /// iPhone: upright everywhere; sideways only while the player is up
    /// (iPad and iPhone Duo's inner display turn freely)
    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        if UIDevice.current.userInterfaceIdiom == .pad || window?.traitCollection.horizontalSizeClass == .regular { return .all }
        if let p = CouchMPVPlayer.current, !p.closing { return .allButUpsideDown }
        return .portrait
    }

    /// (a scene delegate, for the quick actions on the app's icon)
    func application(_ application: UIApplication, configurationForConnecting connectingSceneSession: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: connectingSceneSession.role)
        c.delegateClass = CouchScene.self
        return c
    }
}

/// Long-press the app's icon: Search, Continue Watching, Clips. Each is a couch:// link.
final class CouchScene: NSObject, UIWindowSceneDelegate {
    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        if let s = options.shortcutItem { CouchGo.send(s.type) }
    }
    func windowScene(_ windowScene: UIWindowScene, performActionFor shortcutItem: UIApplicationShortcutItem, completionHandler: @escaping (Bool) -> Void) {
        CouchGo.send(shortcutItem.type)
        completionHandler(true)
    }
}
