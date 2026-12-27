// midnite™ couch for iPhone and iPad.

import CoreSpotlight
import SwiftUI

@main
struct CouchApp: App {
    @UIApplicationDelegateAdaptor(CouchDelegate.self) private var delegate
    /// the launch intro is on screen (once per launch)
    @State private var intro = Intro.wanted
    init() {
        // (avatars and other small pictures go through the system's own cache: give it room)
        URLCache.shared = URLCache(memoryCapacity: 32 << 20, diskCapacity: 256 << 20)
        Store.shared.start()
        Devices.shared.start()
        Together.shared.listen()
        // (the app's tint is white: a chosen segment is white, so its words go black to stay readable)
        let seg = UISegmentedControl.appearance()
        seg.selectedSegmentTintColor = .white
        seg.setTitleTextAttributes([.foregroundColor: UIColor.black, .font: UIFont.systemFont(ofSize: 13, weight: .semibold)], for: .selected)
        seg.setTitleTextAttributes([.foregroundColor: UIColor.white.withAlphaComponent(0.8), .font: UIFont.systemFont(ofSize: 13, weight: .medium)], for: .normal)
    }

    /// let in: couch's source is just there (through couch, with your own key; taking access
    /// away cuts it off). The old copies (the real link pasted in, the demo) come off.
    @MainActor private static var adding = false
    @MainActor static func addOurSource() async {
        // (one at a time: two at once would add it twice)
        guard !adding else { return }
        adding = true
        defer { adding = false }
        let mine = { (s: Source) in s.base.contains("midnite.club/s/") || (s.base.contains("midnite.club") && s.base.hasSuffix("/demo")) }
        // (the links people were handed before, kept by their key)
        let old = Set(UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.hasPrefix("crew.source.added.") }.map { String($0.dropFirst("crew.source.added.".count)) })
        guard Account.shared.crew else {
            // (not in, or not any more: nothing of ours stays)
            if ["denied", "revoked"].contains(Account.shared.access) {
                for s in Sources.shared.list where mine(s) || old.contains(SourcesView.key(s.base)) { Sources.shared.remove(s) }
            }
            return
        }
        let r = await SourcesView.api("GET", "/v1/me/source")
        guard let u = r["url"] as? String else { return }
        let want = SourcesView.key(u)
        for s in Sources.shared.list where (mine(s) || old.contains(SourcesView.key(s.base))) && SourcesView.key(s.base) != want { Sources.shared.remove(s) }
        for k in old { UserDefaults.standard.removeObject(forKey: "crew.source.added." + k) }
        if !Sources.shared.list.contains(where: { SourcesView.key($0.base) == want }), (try? await Sources.shared.add(u)) != nil {
            HUD.show("star.circle.fill", "couch's source is ready")
        }
    }

    var body: some Scene {
        WindowGroup {
            Gate { RootView() }
                .overlay { TitleCardsLayer() }
                .overlay {
                    if intro {
                        if Season.christmas, GiftIntro.film != nil {
                            GiftIntro { intro = false }
                        } else {
                            // just midnite × couch, then straight in
                            QuickIntro { intro = false }
                        }
                    }
                }
                .preferredColorScheme(.dark)
                .tint(.white)
                .toggleStyle(CouchSwitch())
                // (once you're in: iOS puts a note up when an icon changes)
                .task(id: intro) {
                    guard !intro else { return }
                    // (the tips too: one came up over the launch while it was still going)
                    try? await Task.sleep(for: .seconds(1))
                    Hints.start()
                    try? await Task.sleep(for: .seconds(1))
                    await Season.dress()
                }
        }
    }
}

enum AppTab: Hashable { case home, me, play, library, lists }

/// Where the app is: the tab and each tab's stack (deep links push here).
@MainActor @Observable
final class Router {
    static let shared = Router()
    var tab: AppTab = .home
    /// how deep a tab's stack is
    func count(_ t: AppTab) -> Int {
        switch t { case .home: home.count; case .play: clips.count; case .library: library.count; case .me: me.count; case .lists: lists.count }
    }
    /// per tab: how deep its stack was when a title's page came up (the bar is away from there on down)
    var detailAt: [AppTab: Int] = [:]
    /// couch's tab bar steps away while a title's page is up
    /// something has the screen to itself (Search over Home), or the keyboard is up: no tab bar
    var hush = false
    var keys = false
    var barHidden: Bool {
        if searching || hush || keys { return true }
        guard let l = detailAt[tab] else { return false }
        return count(tab) >= l
    }
    func titleOpened() {
        let c = searching ? search.count : count(tab)
        titleLevels.insert("\(searching ? "s" : "\(tab)"):\(c)")
        titleOpenedAt = .now
        // (titles open as cards over everything now: the bar isn't hidden for them. Hiding it here kept it
        // hidden on that page after the card closed, e.g. back from a film that never finished loading)
    }
    /// which stack levels are a title's page (those zoom in and out; other pages just slide, with no blur)
    var titleLevels: Set<String> = []
    var titleOpenedAt: Date = .distantPast
    /// the page that was just closed (one level below where you are now) was a title's page; forgets it
    func closedTitle() -> Bool {
        let key = "\(searching ? "s" : "\(tab)"):\(level + 1)"
        return titleLevels.remove(key) != nil
    }
    /// back one page, wherever you are
    func pop() {
        if searching { if !search.isEmpty { search.removeLast() }; return }
        switch tab {
        case .home: if !home.isEmpty { home.removeLast() }
        case .play: if !clips.isEmpty { clips.removeLast() }
        case .library: if !library.isEmpty { library.removeLast() }
        case .me: if !me.isEmpty { me.removeLast() }
        case .lists: if !lists.isEmpty { lists.removeLast() }
        }
    }
    /// the page about to open comes straight off a screen with no navigation bar
    var barlessNext: Bool { !searching && (tab == .home || tab == .play) && count(tab) <= 1 }
    /// how deep you are right now (in Search, its own stack)
    var level: Int { searching ? search.count : count(tab) }
    /// how many pages are open across every tab (it drops the moment you go back)
    var depth: Int { home.count + search.count + me.count + lists.count + clips.count + library.count }
    var home = NavigationPath()
    var search = NavigationPath()
    var me = NavigationPath()
    var lists = NavigationPath()
    /// a title's page asked to open on a season (from "Episode details"): (title id, season)
    var focus: (String, Int)?
    /// after the player: the episode to bring into view on its title's page
    struct EpisodeFocus: Equatable { let title: String; let season: Int; let episode: String; let at: Date }
    var episodeFocus: EpisodeFocus?
    /// the player closed: back on the title's page (opened if it isn't the one on top), a series at the episode
    func backFromPlayer(_ m: MetaPreview, season: Int?, episode: String?) {
        if let s = season, let e = episode { episodeFocus = .init(title: m.id, season: s, episode: e, at: .now) }
        // (once the player has finished going away: a card opened under it while it slid down never grew in)
        guard titles.last?.meta.id != m.id else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(450))
            if self.titles.last?.meta.id != m.id { self.present(m) }
        }
    }
    var clips = NavigationPath()
    /// a moment someone shared (couch://title/…?at=…), waiting on that title's page
    var moment: Moment?
    /// Settings, as a sheet (the gear on your page, or anything that needs it)
    var settings = false
    /// Search is open (from the button at the top right, or a long pull on Home)
    var searching = false
    var library = NavigationPath()
    var paywall = false
    /// "throw a watch party" for this title (from a title's long-press menu)
    var party: MetaPreview?
    /// what just happened, said in the middle of the screen
    var hud: HUDMessage?
    /// couch://list/<id>: a list someone shared, being looked at
    var sharedList: SharedListRef?
    /// "New list…" for this title (the name is asked for)
    var newListFor: MetaPreview?
    /// couch://source?url=…: a source someone sent you, waiting for your yes
    var offeredSource: String?
    /// the scenes game is switched on (the couch server says; remembered)
    var scenes = UserDefaults.standard.object(forKey: "config.scenes") as? Bool ?? false

    /// couch://play/daily: open Scenes (and start today's five)
    var wantsPlay = false
    var autoStart: String?

    func loadConfig() async {
        struct C: Decodable { let scenes: Bool }
        guard let c = try? await Net.json(URL(string: crewURL + "/config")!, as: C.self, fresh: true) else { return }
        scenes = c.scenes
        UserDefaults.standard.set(c.scenes, forKey: "config.scenes")
        if c.scenes, wantsPlay { tab = .play }
    }

    /// An IMDb id: it's a film or a show; whichever the catalogue has.
    private func find(id: String) async {
        if let m = try? await Cinemeta.shared.meta(.movie, id) { open(m.preview) }
        else if let m = try? await Cinemeta.shared.meta(.series, id) { open(m.preview) }
        else { HUD.show("questionmark.circle", "couch couldn't find that title") }
    }
    /// Any other page (Netflix, a review, a trailer): its name, tidied, looked up in the catalogue.
    private func find(page: URL) async {
        HUD.show("magnifyingglass", "Looking that up…")
        var r = URLRequest(url: page)
        r.timeoutInterval = 10
        r.setValue("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1", forHTTPHeaderField: "user-agent")
        var name = ""
        if let (d, _) = try? await URLSession.shared.data(for: r), let html = String(data: d.prefix(200_000), encoding: .utf8) ?? String(data: d.prefix(200_000), encoding: .isoLatin1) {
            for pattern in [#"<meta[^>]+property=["']og:title["'][^>]+content=["']([^"']+)["']"#, #"<meta[^>]+content=["']([^"']+)["'][^>]+property=["']og:title["']"#, #"<title[^>]*>([^<]+)</title>"#] {
                if let m = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive]).firstMatch(in: html, range: NSRange(html.startIndex..., in: html)),
                   let g = Range(m.range(at: 1), in: html) {
                    name = String(html[g])
                    break
                }
            }
        }
        // "Watch Dark | Netflix Official Site", "Dark (TV Series 2017-2020) - IMDb", "Dark - Rotten Tomatoes"
        name = name.replacingOccurrences(of: "&amp;", with: "&").replacingOccurrences(of: "&#x27;", with: "'").replacingOccurrences(of: "&#39;", with: "'").replacingOccurrences(of: "&quot;", with: "\"")
        if let cut = name.range(of: #"\s*[|\-–—:]\s*(Netflix|IMDb|Rotten Tomatoes|Prime Video|Disney\+|Apple TV|Max|Hulu|YouTube|Letterboxd|Wikipedia|JustWatch|TMDB|Trakt).*$"#, options: [.regularExpression, .caseInsensitive]) { name.removeSubrange(cut) }
        name = name.replacingOccurrences(of: #"^Watch\s+"#, with: "", options: [.regularExpression, .caseInsensitive])
            .replacingOccurrences(of: #"\s*\((TV (Mini )?Series|Video|TV Movie)?\s*\d{4}[^)]*\)"#, with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        guard name.count >= 2 else {
            HUD.show("questionmark.circle", "couch couldn't tell which title that is")
            return
        }
        let hits = await Cinemeta.shared.search(name)
        if let pick = hits.first(where: { $0.name.compare(name, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }) ?? hits.first {
            open(pick)
        } else {
            // nothing by that exact name: Search, with it typed in
            tab = .home
            HUD.show("questionmark.circle", "Nothing called \"\(name)\"")
        }
    }

    /// a page, on top of wherever you are
    func push(_ p: Page) {
        if searching { search.append(p); return }
        switch tab {
        case .me: me.append(p)
        case .library: library.append(p)
        case .lists: lists.append(p)
        case .play: clips.append(p)
        default: home.append(p)
        }
    }

    /// the title pages open, as cards over everything (see TitleCards)
    var titles: [TitleCard] = []
    /// slide: up from the bottom over a blur (from Clips), instead of growing out of a poster
    func present(_ m: MetaPreview, from: CGRect? = nil, slide: Bool = false, source: FrameBox? = nil, wide: Bool? = nil) {
        // (the keyboard goes: a title opened from search shouldn't open with it still up over the page)
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        titleOpened()
        let card = TitleCard(meta: m, from: slide ? nil : from)
        card.slide = slide
        card.source = slide ? nil : source
        card.wideArt = wide
        TitleCard.snapshotBehind(into: card)
        titles.append(card)
    }
    func open(_ m: MetaPreview) { present(m) }

    /// couch://title/<type>/<id>, couch://pro
    func handle(_ url: URL) {
        guard url.scheme == "couch" else { return }
        let parts = url.pathComponents.filter { $0 != "/" }
        switch url.host {
        case "title":
            if parts.count >= 2, let k = Kind(rawValue: parts[0]) {
                let id = parts[1].removingPercentEncoding ?? parts[1]
                let metaId = id.components(separatedBy: ":")[0]
                // a moment someone shared from the player: the title's page offers to play from there
                if let at = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "at" })?.value.flatMap(Double.init), at > 0 {
                    moment = Moment(id: metaId, videoId: id, at: at)
                }
                open(MetaPreview(id: metaId, type: k, name: ""))
            }
        case "pro":
            paywall = true
        case "watch":
            // play this title (a widget's Play button, a notification's)
            if parts.count >= 2, let k = Kind(rawValue: parts[0]) {
                let id = (parts[1].removingPercentEncoding ?? parts[1]).components(separatedBy: ":")[0]
                Task {
                    if let m = try? await Cinemeta.shared.meta(k, id) { await Playback.shared.play(m) } else { open(MetaPreview(id: id, type: k, name: "")) }
                }
            }
        case "find":
            // a link shared to couch: an IMDb id, or a page whose name says which title it is
            let q = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems
            if let id = q?.first(where: { $0.name == "id" })?.value, id.hasPrefix("tt") {
                Task { await find(id: id) }
            } else if let u = q?.first(where: { $0.name == "u" })?.value.flatMap(URL.init(string:)) {
                Task { await find(page: u) }
            }
        case "continue":
            // what you were last watching, playing
            guard let p = Library.shared.continueWatching.first else {
                tab = .home
                return
            }
            Task {
                if let m = try? await Cinemeta.shared.meta(p.meta.type, p.meta.id) {
                    await Playback.shared.play(m, episode: m.videos?.first { $0.id == p.videoId })
                }
            }
        case "list":
            if let id = parts.first ?? url.pathComponents.last, id.count >= 8 {
                // an invitation to edit it with them: you're put on the list, and it opens among yours
                if let code = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "join" })?.value {
                    Task {
                        if let e = await Library.shared.join(id, code: code) {
                            HUD.show("exclamationmark.triangle", e)
                        } else {
                            UserDefaults.standard.set(id, forKey: "lists.which")
                            HUD.show("person.2.fill", "You're on the list")
                            tab = .me
                            me.append(Page.myLists)
                        }
                    }
                } else {
                    sharedList = SharedListRef(id: id)
                }
            }
        case "source":
            // a link to add a source (a friend sends it; nothing is added without asking)
            if let u = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "url" })?.value,
               u.hasPrefix("https://") || u.hasPrefix("http://") { offeredSource = u }
        case "match":
            // Pick Together: a friend started one, or there's something you both want
            titles = []
            push(.pick(parts.first))
        case "play":
            wantsPlay = true
            autoStart = parts.first ?? "daily"
            if scenes { tab = .play }
        case "tab":
            switch parts.first {
            case "search": searching = true
            case "play": wantsPlay = true; if scenes { tab = .play }
            case "library": tab = .library
            case "settings": settings = true
            default: tab = .home
            }
        default:
            break
        }
    }
}

struct RootView: View {
    @State private var router = Router.shared
    @State private var playback = Playback.shared
    @State private var devices = Devices.shared
    @State private var listName = ""
    /// your picture, cut to a circle at the size a tab's icon is drawn
    @State private var face: UIImage?
    @Environment(\.scenePhase) private var phase

    // (in two halves: as one expression it's too much for the compiler)
    private var tabs: some View {
        TabView(selection: $router.tab) {
            Tab("Home", systemImage: "house.fill", value: AppTab.home) {
                NavigationStack(path: $router.home) { HomeView().withDestinations() }.modifier(TabArrive(tab: .home))
            }
            if router.scenes {
                // Clips: scenes to flick through (the scenes game is the button at its top)
                Tab("Clips", systemImage: "play.rectangle.on.rectangle.fill", value: AppTab.play) {
                    NavigationStack(path: $router.clips) { ClipsFeedView().withDestinations() }.modifier(TabArrive(tab: .play))
                }
            }
            Tab("My couch", systemImage: "sofa.fill", value: AppTab.library) {
                NavigationStack(path: $router.library) { LibraryView().withDestinations() }.modifier(TabArrive(tab: .library))
            }
            // your own page, at the end of the one bar (not a button off to the side)
            Tab(value: AppTab.me) {
                NavigationStack(path: $router.me) { MyPage().withDestinations() }.modifier(TabArrive(tab: .me))
            } label: {
                // (your picture, when you have one)
                Label { Text("Me") } icon: {
                    if let face { Image(uiImage: face) } else { Image(systemName: "person.crop.circle.fill") }
                }
            }
        }
        .overlay(alignment: .top) { StatusBlur() }
        .modifier(WithCouchBar(face: face))
        // (a tick under the thumb as you change tabs)
        .sensoryFeedback(.selection, trigger: router.tab)
        .task(id: Account.shared.avatar ?? "") {
            guard let a = Account.shared.avatar, let u = URL(string: a), let img = await Pictures.shared.image(u, px: 128) else {
                face = nil
                return
            }
            let side: CGFloat = 28
            let round = UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { _ in
                UIBezierPath(ovalIn: CGRect(x: 0, y: 0, width: side, height: side)).addClip()
                img.draw(in: CGRect(x: 0, y: 0, width: side, height: side))
            }
            face = round.withRenderingMode(.alwaysOriginal)
        }
    }

    var body: some View {
        tabs
        // (text grows with your iPhone's setting up to XXL; past that rows and cards were drawn for the
        // biggest accessibility sizes, which spilled out of them)
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        // the widgets read what the app last wrote: write it again once Pro is
        // known and whenever the app comes forward (else they stay "locked" or stale)
        .onChange(of: Account.shared.pro, initial: true) { _, _ in Library.shared.refreshWidgets() }
        .onChange(of: phase) { _, p in
            if p == .active {
                if TouchDebug.on { TouchDebug.apply() }
                if let u = CouchGo.take() { router.handle(u) }
                Library.shared.refreshWidgets()
                Task { await LibrarySync.shared.run() }
                Task { await Crew.shared.refresh() }
            }
        }
        .overlay(alignment: .bottom) {
            // above the tab bar: what your other device is playing
            if let d = devices.playingElsewhere {
                DeviceBar(device: d)
                    // (above the tab bar; down at the foot of the screen when the tab bar is away, so it isn't in the middle of a title's page)
                    .padding(.bottom, router.barHidden ? 0 : 64)
                    .animation(.timingCurve(0.2, 0.9, 0.3, 1, duration: 0.45), value: router.barHidden)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.snappy, value: devices.playingElsewhere?.id)
        .onOpenURL { router.handle($0) }
        // Siri, Shortcuts, the Action button, Control Center, the icon's quick actions
        .onReceive(NotificationCenter.default.publisher(for: CouchGo.note)) { _ in
            if let u = CouchGo.take() { router.handle(u) }
        }
        // a widget's "+" (the app is woken in the background for it)
        .onReceive(NotificationCenter.default.publisher(for: .init("couch.intent.save"))) { n in
            guard let id = n.userInfo?["id"] as? String, let k = Kind(rawValue: n.userInfo?["kind"] as? String ?? "") else { return }
            Library.shared.toggleList(MetaPreview(id: id, type: k, name: n.userInfo?["name"] as? String ?? ""))
        }
        // Handoff: a title open on your other iPhone or iPad
        .onContinueUserActivity("com.midnite.couch.title") { a in
            if let id = a.userInfo?["id"] as? String, let k = Kind(rawValue: a.userInfo?["type"] as? String ?? "") {
                router.open(MetaPreview(id: id, type: k, name: a.title ?? ""))
            }
        }
        // a title tapped in the iPhone's own search
        .onContinueUserActivity(CSSearchableItemActionType) { a in
            if let id = a.userInfo?[CSSearchableItemActivityIdentifier] as? String, let u = URL(string: "couch://\(id)") { router.handle(u) }
        }
        .task { await router.loadConfig() }
        .task {
            await Account.shared.restore()
            await Simkl.shared.sync()
        }
        // notifications: set up for whoever is signed in (asked once, a moment after the first sign-in)
        .task(id: Account.shared.personId ?? "") {
            await LibrarySync.shared.run()
            await Notes.shared.start()
            if Account.shared.isPerson, Notes.shared.allowed == nil {
                try? await Task.sleep(for: .seconds(5))
                if !Task.isCancelled { await Notes.shared.ask() }
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)) { _ in
            // back from another app (or another device): catch up
            Task { await Simkl.shared.sync() }
            Task { await Crew.shared.publishProfile() }
        }
        .task {
            // (downloads still going from last time pick up again)
            _ = Downloads.shared
            await Sources.shared.refresh()
        }
        .task(id: "\(Account.shared.personId ?? "")|\(Account.shared.access)") { await CouchApp.addOurSource() }
        .task {
            // `-open couch://…` at launch (used by the CI screenshots)
            let a = ProcessInfo.processInfo.arguments
            if let i = a.firstIndex(of: "-open"), i + 1 < a.count, let u = URL(string: a[i + 1]) { router.handle(u) }
            #if DEBUG
            // (on their own, and once: this page's task is called off when the player covers it, and starts
            // again when it's back, so every wait was cut short and the check ran over itself)
            // (the demo's films, for a Home with something on it)
            if a.contains("-withDemo"), !Sources.shared.any { _ = try? await Sources.shared.add("https://midnite.club/demo") }
            if !Pretend.checking {
                Pretend.checking = true
                Task { @MainActor in
                    if a.contains("-drill") { await Downloads.shared.drill() }
                    if a.contains("-playerDrill") { await Playback.shared.drill() }
                    if a.contains("-playCheck") { if a.contains("-moments") { await Playback.shared.momentsCheck() } else if a.contains("-tracks") { await Playback.shared.tracksCheck() } else if a.contains("-card") { await Playback.shared.cardCheck() } else { await Playback.shared.playCheck() } }
                }
            }
            #endif
        }
        .sheet(isPresented: $router.paywall) { ProView() }
        .sheet(isPresented: $router.settings) {
            NavigationStack {
                SettingsView()
                    .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { router.settings = false } } }
            }
            .preferredColorScheme(.dark)
            .tint(.white)
            .overlay { HUDOverlay() }
        }
        .sheet(item: $router.party) { PartySheet(meta: $0) }
        .fullScreenCover(isPresented: $router.searching, onDismiss: { router.search = NavigationPath() }) {
            NavigationStack(path: $router.search) {
                SearchView()
                    .withDestinations()
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { router.searching = false } } }
            }
            .preferredColorScheme(.dark)
            .tint(.white)
            .overlay { HUDOverlay() }
        }
        .sheet(item: $router.sharedList) { r in NavigationStack { SharedListView(id: r.id).withDestinations() } }
        .overlay { HUDOverlay() }
        .alert("New list", isPresented: Binding(get: { router.newListFor != nil }, set: { if !$0 { router.newListFor = nil; listName = "" } })) {
            TextField("Halloween, with dad…", text: $listName)
            Button("Create") {
                if let l = Library.shared.newList(listName, with: router.newListFor) { HUD.show("text.badge.plus", "Made \"\(l.name)\"") }
                router.newListFor = nil
                listName = ""
            }
            Button("Cancel", role: .cancel) { router.newListFor = nil; listName = "" }
        }
        .alert("Add this source?", isPresented: Binding(get: { router.offeredSource != nil }, set: { if !$0 { router.offeredSource = nil } })) {
            Button("Add") {
                if let u = router.offeredSource { Task { _ = try? await Sources.shared.add(u) } }
                router.offeredSource = nil
            }
            Button("Cancel", role: .cancel) { router.offeredSource = nil }
        } message: {
            Text("couch will show and play what this server has:\n\(URL(string: router.offeredSource ?? "")?.host ?? "")\nOnly add sources you trust.")
        }
        .alert("couch", isPresented: Binding(get: { playback.problem != nil }, set: { if !$0 { playback.problem = nil } })) {
            if !Sources.shared.any {
                Button("Add a source") {
                    router.settings = true
                }
            }
            Button("OK", role: .cancel) {}
        } message: {
            Text(playback.problem ?? "")
        }
        .overlay {
            if playback.finding != nil {
                VStack(spacing: 10) {
                    CouchLoader(width: 96)
                    Text("finding a stream…").font(.footnote).foregroundStyle(.secondary)
                }
                    .padding(22)
                    .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.2), value: playback.finding)
    }
}

/// A title's page opens out of the poster you tapped (it grows from it, the
/// rest blurring away) and goes back into it: pull the page down and it
/// follows your finger, shrinking toward the poster, and returns to it when
/// you let go. iOS's own zoom, tied to each poster by the title's id.
private struct ZoomSpaceKey: EnvironmentKey { static let defaultValue: Namespace.ID? = nil }
extension EnvironmentValues {
    var zoomSpace: Namespace.ID? {
        get { self[ZoomSpaceKey.self] }
        set { self[ZoomSpaceKey.self] = newValue }
    }
}
extension View {
    /// on a poster or card: where its title's page grows from and returns to
    @ViewBuilder func zoomSource(_ id: String, in space: Namespace.ID?) -> some View {
        if let space { matchedTransitionSource(id: id, in: space) } else { self }
    }
}
/// A capsule at the foot of a taller space (the bar's outline, for a view that reaches well above the bar).
private struct FootCapsule: Shape {
    let height: CGFloat
    func path(in r: CGRect) -> Path {
        Path(roundedRect: CGRect(x: r.minX, y: r.maxY - height, width: r.width, height: height), cornerRadius: height / 2, style: .circular)
    }
}

/// couch's own tab bar over the app: it slides away under a title's page, and back.
private struct WithCouchBar: ViewModifier {
    let face: UIImage?
    @State private var router = Router.shared
    func body(content: Content) -> some View {
        content
            .overlay(alignment: .bottom) {
                CouchTabBar(face: face)
                    .offset(y: router.barHidden ? 130 : 0)
                    .opacity(router.barHidden ? 0 : 1)
                    .allowsHitTesting(!router.barHidden)
                    .animation(.timingCurve(0.2, 0.9, 0.3, 1, duration: 0.45), value: router.barHidden)
                    .ignoresSafeArea(.keyboard)
            }
            // (never riding on top of the keyboard)
            .ignoresSafeArea(.keyboard, edges: .bottom)
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in router.keys = true }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in router.keys = false }
            .onChange(of: router.depth) { _, _ in
                // (a stack that's shorter than where its title page was: that page is gone)
                for (t, l) in router.detailAt where router.count(t) < l { router.detailAt[t] = nil }
            }
    }
}

/// couch's tab bar: a dark pane of glass with the light of the page caught along its top edge.
/// Tap a tab, or press and slide along the bar: the lit pill follows your thumb.
struct CouchTabBar: View {
    let face: UIImage?
    @State private var router = Router.shared
    @State private var width: CGFloat = 0
    /// a finger is on the bar
    @State private var pressing = false
    /// the tab the press began on, and whether it has slid off it since
    @State private var began: AppTab?
    @State private var slid = false
    @Namespace private var pill
    /// a tap's bounce: the tab's icon, and the bar itself like a bubble
    @State private var bump: [AppTab: Int] = [:]
    @State private var wobble = 0

    private var tabs: [AppTab] { router.scenes ? [.home, .play, .library, .me] : [.home, .library, .me] }

    private func name(_ t: AppTab) -> String {
        switch t { case .home: "Home"; case .play: "Clips"; case .library: "My couch"; case .me: "Me"; case .lists: "Lists" }
    }
    private func home(_ t: AppTab) {
        switch t { case .home: router.home = .init(); case .play: router.clips = .init(); case .library: router.library = .init(); case .me: router.me = .init(); case .lists: router.lists = .init() }
    }
    private func tab(at x: CGFloat) -> AppTab {
        let n = CGFloat(tabs.count)
        let i = Int(((x - 6) / max(1, (width - 12) / n)).rounded(.down))
        return tabs[min(max(i, 0), tabs.count - 1)]
    }

    @ViewBuilder private func icon(_ t: AppTab, on: Bool) -> some View {
        switch t {
        case .library:
            // (couch's own mark: in outline, filled when you're there)
            Image(on ? "CouchTabFill" : "CouchTabLine").resizable().scaledToFit().frame(width: 30, height: 21)
        case .me:
            if let face {
                Image(uiImage: face).resizable().frame(width: 24, height: 24).clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous).strokeBorder(.white.opacity(on ? 0.95 : 0), lineWidth: 1.5))
            } else {
                Image(systemName: "person.crop.circle").font(.system(size: 21)).symbolVariant(on ? .fill : .none)
            }
        case .play:
            Image(systemName: "play.rectangle.on.rectangle").font(.system(size: 20)).symbolVariant(on ? .fill : .none)
        default:
            Image(systemName: "house").font(.system(size: 21)).symbolVariant(on ? .fill : .none)
        }
    }

    private func item(_ t: AppTab) -> some View {
        let on = router.tab == t
        return VStack(spacing: 3) {
            icon(t, on: on).frame(height: 26)
                .keyframeAnimator(initialValue: 1.0, trigger: bump[t] ?? 0) { v, s in v.scaleEffect(s) } keyframes: { _ in
                    CubicKeyframe(0.8, duration: 0.08)
                    SpringKeyframe(1.22, duration: 0.16, spring: .init(duration: 0.2, bounce: 0.5))
                    SpringKeyframe(0.94, duration: 0.12)
                    SpringKeyframe(1.0, duration: 0.24, spring: .init(duration: 0.3, bounce: 0.6))
                }
            Text(name(t)).font(.system(size: 10.5, weight: .medium))
        }
        .foregroundStyle(on ? .white : .white.opacity(0.5))
        .frame(maxWidth: .infinity)
        .frame(height: 50)
        .background {
            if on {
                // (the lit pill: glass, a touch bigger under your thumb)
                // (round under your picture, a pill under the others)
                (t == .me ? AnyShape(Circle()) : AnyShape(Capsule())).fill(.white.opacity(0.08))
                    .frame(width: t == .me ? 54 : nil, height: t == .me ? 54 : nil)
                    .matchedGeometryEffect(id: "pill", in: pill)
                    .scaleEffect(pressing ? 1.09 : 1)
            }
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name(t))
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { if on { home(t) } else { router.tab = t } }
    }

    var body: some View {
        HStack(spacing: 2) {
            ForEach(tabs, id: \.self) { item($0) }
        }
        .padding(.horizontal, 6)
        .frame(height: 62)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        // darkened liquid glass: what's behind shows through sharp (not blurred), a bit darker, with a light-catching rim
        .background { BarGlass().allowsHitTesting(false).shadow(color: .black.opacity(0.35), radius: 14, y: 5) }
        // (it comes up from below as the launch lands)
        .offset(y: LandingState.shared.landed ? 0 : 110)
        .contentShape(Capsule())
        // one press for the whole bar: a tap picks, a slide carries the pill along with it
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged { v in
                    let t = tab(at: v.location.x)
                    if began == nil { began = router.tab; slid = false; pressing = true }
                    if abs(v.translation.width) > 8 { slid = true }
                    if t != router.tab { router.tab = t }
                }
                .onEnded { v in
                    // (a plain tap on the tab you were already in: back to its first page)
                    if !slid, let b = began, tab(at: v.location.x) == b { home(b) }
                    bump[tab(at: v.location.x), default: 0] += 1
                    wobble += 1
                    began = nil; pressing = false
                }
        )
        // (boing: squashed a touch, then springing past its size and settling)
        .keyframeAnimator(initialValue: CGSize(width: 1, height: 1), trigger: wobble) { v, s in v.scaleEffect(s) } keyframes: { _ in
            CubicKeyframe(CGSize(width: 1.03, height: 0.93), duration: 0.08)
            SpringKeyframe(CGSize(width: 0.985, height: 1.04), duration: 0.14, spring: .init(duration: 0.18, bounce: 0.5))
            SpringKeyframe(CGSize(width: 1.006, height: 0.99), duration: 0.12)
            SpringKeyframe(CGSize(width: 1, height: 1), duration: 0.22, spring: .init(duration: 0.3, bounce: 0.55))
        }
        .frame(maxWidth: 420)
        .padding(.horizontal, 36)
        .padding(.bottom, 2)
        .animation(.spring(duration: 0.3, bounce: 0.25), value: router.tab)
        .animation(.spring(duration: 0.25, bounce: 0.4), value: pressing)
    }
}

/// A tab's page arrives from the side you moved toward, out of a blur: going
/// right it slides in from the right, going left from the left.
private struct TabArrive: ViewModifier {
    let tab: AppTab
    @State private var shift: CGFloat = 0
    @State private var haze: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var still

    private func place(_ t: AppTab) -> Int {
        switch t { case .home: 0; case .play: 1; case .library: 2; case .lists: 3; case .me: 4 }
    }
    func body(content: Content) -> some View {
        content
            // (a tab comes up out of the dark, where it stands: no sliding)
            .opacity(1 - haze)
            .onChange(of: Router.shared.tab) { old, new in
                guard new == tab, old != new, !still else { return }
                haze = 1
                withAnimation(.easeOut(duration: 0.3)) { haze = 0 }
            }
    }
}

/// Which title pages are open over a screen (so it can blur away behind them).
@MainActor @Observable final class ZoomDepth {
    /// goes up each time a title's page opens over this screen
    var pulse = 0
}
private struct Destinations: ViewModifier {
    @Namespace private var zoom
    @State private var depth = ZoomDepth()
    @State private var haze: CGFloat = 1
    @State private var mist: CGFloat = 0
    func body(content: Content) -> some View {
        content
            // swipe right anywhere on a page to go back (not only from the edge)
            .background(FullSwipeBackInstaller().frame(width: 0, height: 0).allowsHitTesting(false))
            // a breath of blur on the screen you're leaving, as a title's page grows out of its poster:
            // it comes and goes with the zoom itself, so there's nothing left over to clear on the way back
            .scaleEffect(haze)
            .blur(radius: mist)
            .brightness(-0.014 * mist)
            .onChange(of: Router.shared.depth) { old, new in
                guard !UIAccessibility.isReduceMotionEnabled else { return }
                if new > old {
                    // (a title's page is growing over this one: it goes out of focus under it, for as long as that takes;
                    // other pages just slide in, nothing blurs)
                    Task { @MainActor in
                        try? await Task.sleep(for: .milliseconds(40))
                        guard Date.now.timeIntervalSince(Router.shared.titleOpenedAt) < 0.5 else { return }
                        withAnimation(.easeOut(duration: 0.22)) { mist = 22 }
                        try? await Task.sleep(for: .milliseconds(610))
                        mist = 0
                    }
                } else if new < old {
                    // (a page that slid in slides out: no blur on the way back either)
                    guard Router.shared.closedTitle() else { return }
                    // (back: it comes into focus as the card shrinks home, and settles with a little give)
                    mist = 10
                    haze = 0.975
                    withAnimation(.easeOut(duration: 0.42)) { mist = 0 }
                    withAnimation(.spring(duration: 0.6, bounce: 0.35)) { haze = 1 }
                }
            }
            // (couch draws its own tab bar: the room it takes is always there, so nothing jumps when it comes and goes)
            .toolbar(.hidden, for: .tabBar)
            .safeAreaInset(edge: .bottom, spacing: 0) { Color.clear.frame(height: 64 + (Devices.shared.playingElsewhere != nil ? 58 : 0)) }
            .environment(\.zoomSpace, zoom)
            .navigationDestination(for: MetaPreview.self) { m in
                // (titles are cards now: anything still pushing one by value opens it as a card instead)
                Color.clear.onAppear { Router.shared.pop(); Router.shared.present(m) }
            }
    }
}

extension View {
    func withDestinations() -> some View {
        modifier(Destinations()).withPageDestinations()
    }
    func withPageDestinations() -> some View {
        navigationDestination(for: Page.self) { p in
                Group {
                switch p {
                case .member(let who): MemberView(person: who)
                case .friends: FriendsView()
                case .list(let id): ListPage(listId: id)
                case .shared(let id): SharedListView(id: id)
                case .month: MonthView()
                case .newHot: NewHotView()
                case .category(let g): CategoryView(genre: g)
                case .collection(let c): CollectionView(key: c)
                case .arabic(let k): ArabicCollectionView(key: k)
                case .myLists: MyListsView()
                case .notifications: NotificationsView()
                case .game: GameHomeView()
                case .downloads: DownloadsView()
                case .person(let n): PersonView(name: n)
                case .upNext: UpNextView()
                case .pick(let id): if let id { PickView(id: id) } else { PickStartView() }
                case .pickWith(let who): PickStartView(first: who)
                }
                }
                .toolbar(.hidden, for: .tabBar)
                .safeAreaInset(edge: .bottom, spacing: 0) { Color.clear.frame(height: 64) }
            }
    }
}

/// The pages you can go into besides a title's. They're pushed by value, like
/// titles are: a page pushed any other way sits apart from the stack's path,
/// and a title opened from inside it would slide in underneath it.
enum Page: Hashable {
    case member(CrewPerson)
    case friends
    case list(String)
    case shared(String)
    case month
    case newHot
    case category(String)
    /// a collection (Holiday Season, Home of Anime): its name
    case collection(String)
    /// an Arabic collection (Egyptian, Khaleeji…): its key
    case arabic(String)
    /// My Lists (from your page)
    case myLists
    case notifications
    case game
    /// an actor's or creator's page, by name
    case person(String)
    /// new episodes of your shows, by day
    case upNext
    /// what's on the phone
    case downloads
    /// Pick Together: one that's going (its id), or starting one
    case pick(String?)
    case pickWith(CrewPerson)
}

/// A spot in a film or an episode that someone shared from the player.
struct Moment: Equatable {
    var id: String        // the title
    var videoId: String   // the film, or the episode (tt…:season:episode)
    var at: Double        // seconds in
    var clock: String {
        let t = Int(at)
        return t >= 3600 ? String(format: "%d:%02d:%02d", t / 3600, t % 3600 / 60, t % 60) : String(format: "%d:%02d", t / 60, t % 60)
    }
}

/// The tab bar's glass. iOS 26: Apple's clear Liquid Glass, tinted dark (it bends the light at its edge and catches it
/// along the rim by itself). Before that: a dark see-through fill with a drawn rim.
struct BarGlass: View {
    var body: some View {
        if #available(iOS 26.0, *) {
            Capsule().fill(.clear)
                .glassEffect(.clear.tint(.black.opacity(0.66)), in: Capsule())
                .overlay(Capsule().strokeBorder(rim, lineWidth: 0.8).blendMode(.plusLighter))
        } else {
            Capsule().fill(Color.black.opacity(0.72))
                .overlay(Capsule().fill(LinearGradient(colors: [.white.opacity(0.08), .clear], startPoint: .top, endPoint: .center)))
                .overlay(Capsule().strokeBorder(rim, lineWidth: 1))
        }
    }
    /// bright along the top, a glint low on the right, faint between
    private var rim: AngularGradient {
        AngularGradient(colors: [.white.opacity(0.55), .white.opacity(0.08), .white.opacity(0.3), .white.opacity(0.06), .white.opacity(0.55)],
                        center: .center, startAngle: .degrees(-100), endAngle: .degrees(260))
    }
}
