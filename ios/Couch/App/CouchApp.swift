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
    }

    var body: some Scene {
        WindowGroup {
            Gate { RootView() }
                .overlay {
                    if intro {
                        // (the filmed intro when the app carries one, else the drawn one)
                        if let film = Bundle.main.url(forResource: "intro", withExtension: "mp4") {
                            IntroFilm(url: film) { intro = false }
                        } else {
                            IntroView { intro = false }
                        }
                    }
                }
                .preferredColorScheme(.dark)
                .tint(.white)
        }
    }
}

enum AppTab: Hashable { case home, me, play, library, lists }

/// Where the app is: the tab and each tab's stack (deep links push here).
@MainActor @Observable
final class Router {
    static let shared = Router()
    var tab: AppTab = .home
    var home = NavigationPath()
    var search = NavigationPath()
    var me = NavigationPath()
    var lists = NavigationPath()
    /// a title's page asked to open on a season (from "Episode details"): (title id, season)
    var focus: (String, Int)?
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

    func open(_ m: MetaPreview) {
        if searching { search.append(m); return }
        switch tab {
        case .me: me.append(m)
        case .library: library.append(m)
        case .lists: lists.append(m)
        case .play: clips.append(m)
        default:
            tab = .home
            home.append(m)
        }
    }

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
            if let id = parts.first ?? url.pathComponents.last, id.count >= 8 { sharedList = SharedListRef(id: id) }
        case "auth":
            // the Discord app answering a sign-in itself
            Account.shared.authReturned(url)
        case "source":
            // a link to add a source (a friend sends it; nothing is added without asking)
            if let u = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "url" })?.value,
               u.hasPrefix("https://") || u.hasPrefix("http://") { offeredSource = u }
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

    var body: some View {
        TabView(selection: $router.tab) {
            Tab("Home", systemImage: "house.fill", value: AppTab.home) {
                NavigationStack(path: $router.home) { HomeView().withDestinations() }
            }
            if router.scenes {
                // Clips: scenes to flick through (the scenes game is the button at its top)
                Tab("Clips", systemImage: "play.rectangle.on.rectangle.fill", value: AppTab.play) {
                    NavigationStack(path: $router.clips) { ClipsFeedView().withDestinations() }
                }
            }
            Tab("My couch", systemImage: "sofa.fill", value: AppTab.library) {
                NavigationStack(path: $router.library) { LibraryView().withDestinations() }
            }
            // your own page, in the spot off to the side
            Tab(value: AppTab.me, role: .search) {
                NavigationStack(path: $router.me) { MyPage().withDestinations() }
            } label: {
                // (your picture, when you have one)
                Label { Text("Me") } icon: {
                    if let face { Image(uiImage: face) } else { Image(systemName: "person.crop.circle.fill") }
                }
            }
        }
        .overlay(alignment: .top) { StatusBlur() }
        .task(id: Account.shared.discord?.avatar ?? "") {
            guard let a = Account.shared.discord?.avatar, let u = URL(string: a), let img = await Pictures.shared.image(u, px: 128) else {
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
        // the widgets read what the app last wrote: write it again once Pro is
        // known and whenever the app comes forward (else they stay "locked" or stale)
        .onChange(of: Account.shared.pro, initial: true) { _, _ in Library.shared.refreshWidgets() }
        .onChange(of: phase) { _, p in
            if p == .active {
                if let u = CouchGo.take() { router.handle(u) }
                Library.shared.refreshWidgets()
                Task { await LibrarySync.shared.run() }
                Task { await Crew.shared.refresh() }
            }
            if p == .background { Account.shared.wentAway() }
        }
        .overlay(alignment: .bottom) {
            // above the tab bar: what your other device is playing
            if let d = devices.playingElsewhere {
                DeviceBar(device: d)
                    .padding(.bottom, 64)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.snappy, value: devices.playingElsewhere?.id)
        .onOpenURL { router.handle($0) }
        // Siri, Shortcuts, the Action button, Control Center, the icon's quick actions
        .onReceive(NotificationCenter.default.publisher(for: CouchGo.note)) { _ in
            if let u = CouchGo.take() { router.handle(u) }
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
        }
        .task {
            // `-demo` at launch (CI screenshots): with the demo source added
            if ProcessInfo.processInfo.arguments.contains("-demo") { _ = try? await Sources.shared.add(demoSource) }
            await Sources.shared.refresh()
        }
        .task {
            // `-open couch://…` at launch (used by the CI screenshots)
            let a = ProcessInfo.processInfo.arguments
            if let i = a.firstIndex(of: "-open"), i + 1 < a.count, let u = URL(string: a[i + 1]) { router.handle(u) }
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
private struct Destinations: ViewModifier {
    @Namespace private var zoom
    func body(content: Content) -> some View {
        content
            .environment(\.zoomSpace, zoom)
            .navigationDestination(for: MetaPreview.self) { m in
                DetailView(preview: m)
                    .navigationTransition(.zoom(sourceID: m.id, in: zoom))
                    .environment(\.zoomSpace, nil)
            }
    }
}

extension View {
    func withDestinations() -> some View {
        modifier(Destinations())
            .navigationDestination(for: Page.self) { p in
                switch p {
                case .member(let who): MemberView(person: who)
                case .friends: FriendsView()
                case .list(let id): ListPage(listId: id)
                case .shared(let id): SharedListView(id: id)
                case .month: MonthView()
                case .newHot: NewHotView()
                case .category(let g): CategoryView(genre: g)
                case .collection(let c): CollectionView(key: c)
                case .myLists: MyListsView()
                case .notifications: NotificationsView()
                case .game: GameHomeView()
                }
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
    /// My Lists (from your page)
    case myLists
    case notifications
    case game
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
