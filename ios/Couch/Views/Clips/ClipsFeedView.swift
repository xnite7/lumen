// Clips: a famous scene from one title after another, swiped up like reels,
// to find something to watch. Each page is the scene (from ClipCafe, kept on
// couch's side), the title's logo, and Play / Save / the title's page.
// (couch Pro, like scene previews.) The scenes game is the button at the top.

import SwiftUI

struct ClipsFeedView: View {
    @State private var items: [MetaPreview] = []
    @State private var current: String?
    @State private var loading = true
    @State private var account = Account.shared
    @State private var router = Router.shared
    @State private var sound = ClipSound.shared
    @State private var filling = false

    private var nameText: some View {
        Text("Clips").font(.title2.weight(.bold)).foregroundStyle(.white)
            .shadow(color: .black.opacity(0.5), radius: 6)
            .fixedSize()
            .allowsHitTesting(false)
    }

    /// the page's name in the bar itself, so it sits on the buttons' line
    /// (without the glass capsule a bar item gets on iOS 26)
    @ToolbarContentBuilder private var pageName: some ToolbarContent {
        if #available(iOS 26.0, *) {
            ToolbarItem(placement: .topBarLeading) { nameText }.sharedBackgroundVisibility(.hidden)
        } else {
            ToolbarItem(placement: .topBarLeading) { nameText }
        }
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if !account.pro {
                ContentUnavailableView {
                    Label("Clips", systemImage: "play.rectangle.on.rectangle.fill")
                } description: {
                    Text("Flick through famous scenes to find what to watch next. Part of couch Pro.")
                } actions: {
                    Button("See couch Pro") { router.paywall = true }.buttonStyle(.borderedProminent).tint(.white).foregroundStyle(.black)
                }
            } else if items.isEmpty {
                if loading { CouchLoader() } else {
                    ContentUnavailableView("No clips right now", systemImage: "film", description: Text("Try again in a little while."))
                }
            } else {
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 0) {
                        ForEach(items) { m in
                            ReelPage(meta: m, active: current == m.id && router.tab == .play && router.clips.isEmpty && !Playback.shared.isOpen && !router.searching)
                                .containerRelativeFrame([.horizontal, .vertical])
                                .id(m.id)
                        }
                    }
                    .scrollTargetLayout()
                }
                .scrollTargetBehavior(.paging)
                .scrollPosition(id: $current)
                .ignoresSafeArea()
            }
        }
        .toolbar {
            pageName
            ToolbarItemGroup(placement: .topBarTrailing) {
                NavigationLink(value: Page.game) { Image(systemName: "gamecontroller.fill") }.accessibilityLabel("Scenes, the guessing game")
            }
        }
        .toolbarBackground(.hidden, for: .navigationBar)
        .preferredColorScheme(.dark)
        .task(id: account.pro) { await load() }
        .onAppear {
            // (a link to the game lands on this tab: go on into it)
            if router.wantsPlay, router.clips.isEmpty { router.clips.append(Page.game) }
        }
        .onChange(of: router.wantsPlay) { _, w in if w, router.clips.isEmpty { router.clips.append(Page.game) } }
        .onChange(of: current) { _, id in
            if let id, !Kept.shown.contains(id) { Kept.shown.append(id) }
            // near the end: more
            if let id, let i = items.firstIndex(where: { $0.id == id }), i >= items.count - 3 { Task { await load(more: true) } }
        }
    }

    /// what's been looked at for a scene already (with or without one)
    @State private var tried: Set<String> = []
    @State private var pool: [MetaPreview] = []

    /// Titles found to have a scene, kept between launches (so the tab opens on
    /// one at once), and what was shown lately (so it isn't the same few again).
    private enum Kept {
        static var file: URL { FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("clips-good.json") }
        static func good() -> [MetaPreview] { (try? JSONDecoder().decode([MetaPreview].self, from: Data(contentsOf: file))) ?? [] }
        static func add(_ m: MetaPreview) {
            var l = good()
            guard !l.contains(where: { $0.id == m.id }) else { return }
            l.append(m)
            if let d = try? JSONEncoder().encode(Array(l.suffix(600))) { try? d.write(to: file, options: .atomic) }
        }
        static func drop(_ id: String) {
            let l = good().filter { $0.id != id }
            if let d = try? JSONEncoder().encode(l) { try? d.write(to: file, options: .atomic) }
        }
        static var shown: [String] {
            get { UserDefaults.standard.stringArray(forKey: "clips.shown") ?? [] }
            set { UserDefaults.standard.set(Array(newValue.suffix(200)), forKey: "clips.shown") }
        }
    }

    /// The feed. It opens at once on titles already known to have a scene
    /// (ones you haven't been shown lately first), while more are looked for
    /// in the background: what's trending and the Top 10s where you are, the
    /// couch's own list of famous scenes, and the popular films and series
    /// well past the first page, all shuffled. Only titles that really have
    /// a scene get a page.
    private func load(more: Bool = false) async {
        guard account.pro, more || items.isEmpty, !filling else { return }
        filling = true
        loading = items.isEmpty
        defer { loading = false; filling = false }
        if items.isEmpty {
            let lately = Set(Kept.shown)
            let good = Kept.good().shuffled()
            let first = good.filter { !lately.contains($0.id) } + good.filter { lately.contains($0.id) }
            for m in first.prefix(5) where tried.insert(m.id).inserted {
                items.append(m)
                if current == nil { current = m.id }
            }
            if !items.isEmpty { loading = false }
        }
        if pool.isEmpty { pool = await gather() }
        // several at a time: most of the wait was asking about titles one by one
        var added = 0
        var rest = pool.filter { !tried.contains($0.id) }[...]
        while added < 6, !rest.isEmpty {
            let batch = Array(rest.prefix(5))
            rest = rest.dropFirst(5)
            batch.forEach { tried.insert($0.id) }
            let hits = await withTaskGroup(of: MetaPreview?.self) { g -> [MetaPreview] in
                for m in batch { g.addTask { await Clips.shared.url(for: m) != nil ? m : nil } }
                var l: [MetaPreview] = []
                for await h in g { if let h { l.append(h) } }
                return l
            }
            for m in batch where hits.contains(where: { $0.id == m.id }) {
                items.append(m)
                Kept.add(m)
                if current == nil { current = m.id }
                loading = false
                added += 1
            }
        }
    }

    /// Everything a scene might be found for, shuffled.
    private func gather() async -> [MetaPreview] {
        struct R: Decodable { let rows: [HomeView.ServerRow] }
        async let rowsA = Net.json(URL(string: crewURL + "/rows")!, as: R.self)
        // popular films and series: the first page and two more from further down, a different pair each visit
        let pages = [0] + Array([100, 200, 300, 400, 500, 600].shuffled().prefix(2))
        var cats: [MetaPreview] = []
        await withTaskGroup(of: [MetaPreview].self) { g in
            for skip in pages {
                g.addTask { (try? await Cinemeta.shared.catalog(.movie, skip: skip)) ?? [] }
                g.addTask { (try? await Cinemeta.shared.catalog(.series, skip: skip)) ?? [] }
            }
            for await l in g { cats += l }
        }
        let hot = ((try? await rowsA)?.rows ?? []).filter { $0.kind == "row" || $0.kind == "top10" }.flatMap(\.items)
        // the couch's own list of famous scenes (ids only: named from the catalogue, a few at a time)
        var famous: [MetaPreview] = []
        if let tok = await Account.shared.token() {
            var r = URLRequest(url: URL(string: crewURL + "/v1/game/feed")!)
            r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
            struct F: Decodable { let ids: [String] }
            if let (d, _) = try? await Net.session.data(for: r), let f = try? JSONDecoder().decode(F.self, from: d) {
                let have = Set(cats.map(\.id))
                let ids = f.ids.filter { !have.contains($0) }.prefix(24)
                await withTaskGroup(of: MetaPreview?.self) { g in
                    for id in ids { g.addTask { (try? await Cinemeta.shared.meta(.movie, id))?.preview } }
                    for await m in g { if let m { famous.append(m) } }
                }
            }
        }
        var seen = Set<String>()
        let lately = Set(Kept.shown)
        let all = (hot.shuffled().prefix(12) + (famous + cats + hot).shuffled()).filter { $0.id.hasPrefix("tt") && seen.insert($0.id).inserted }
        // (what you were shown lately goes to the back)
        return all.filter { !lately.contains($0.id) } + all.filter { lately.contains($0.id) }
    }
}

/// One clip: the scene filling the screen, the title's logo and what to do with it.
struct ReelPage: View {
    let meta: MetaPreview
    let active: Bool
    @State private var url: URL?
    @State private var playing = false
    @State private var none = false
    @State private var lib = Library.shared
    @State private var sound = ClipSound.shared

    var body: some View {
        ZStack {
            // the scene fills the whole screen (cropped at the sides), its art until it starts
            Color.black.overlay {
                ZStack {
                    Art(url: meta.backdropURL, fallback: meta.posterURL, px: 1400)
                    if let url {
                        LoopingVideo(url: url, active: active, playing: $playing, muted: !sound.on)
                            .opacity(playing ? 1 : 0)
                            .animation(.easeInOut(duration: 0.4), value: playing)
                    }
                }
            }
            .clipped()
            .contentShape(Rectangle())
            .onTapGesture { sound.on.toggle() }
            // (so the words read on any frame)
            LinearGradient(stops: [.init(color: .black.opacity(0.45), location: 0), .init(color: .clear, location: 0.2), .init(color: .clear, location: 0.5), .init(color: .black.opacity(0.85), location: 1)],
                           startPoint: .top, endPoint: .bottom)
                .allowsHitTesting(false)

            VStack(alignment: .leading, spacing: 12) {
                Spacer()
                NavigationLink(value: meta) {
                    TitleLogo(meta: meta, maxHeight: 70, maxWidth: 230)
                }
                .buttonStyle(PressScale())
                HStack(alignment: .bottom) {
                    Text(([meta.type == .movie ? "Movie" : "Series", meta.year].filter { !$0.isEmpty } + (meta.genres ?? []).prefix(2)).joined(separator: "  ·  "))
                        .font(.footnote).foregroundStyle(.white.opacity(0.8))
                    Spacer(minLength: 8)
                    // (sound, right above My List)
                    ClipSoundButton(always: true)
                }
                HStack(spacing: 10) {
                    Button {
                        Task { if let d = try? await Cinemeta.shared.meta(meta.type, meta.id) { await Playback.shared.play(d) } }
                    } label: { Label("Play", systemImage: "play.fill") }
                        .buttonStyle(PillButton())
                    Button {
                        let was = lib.inList(meta.id)
                        withAnimation(.snappy) { lib.toggleList(meta) }
                        HUD.show(was ? "bookmark.slash" : "bookmark.fill", was ? "Removed from My List" : "Saved to My List")
                    } label: {
                        Label("My List", systemImage: lib.inList(meta.id) ? "checkmark" : "plus").contentTransition(.symbolEffect(.replace))
                    }
                    .buttonStyle(PillButton(primary: false))
                }
            }
            .padding(.horizontal, Theme.pad)
            .padding(.bottom, 110)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .foregroundStyle(.white)
        .task(id: active) {
            // fetched when it's the one on screen (or about to be)
            guard active, url == nil, !none else { return }
            url = await Clips.shared.url(for: meta)
            none = url == nil
        }
        .contextMenu { TitleMenu(meta: meta) }
        .accessibilityElement(children: .contain)
    }
}
