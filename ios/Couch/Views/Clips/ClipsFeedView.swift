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
                ClipSoundButton(always: true)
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
            // near the end: more
            if let id, let i = items.firstIndex(where: { $0.id == id }), i >= items.count - 3 { Task { await load(more: true) } }
        }
    }

    /// what's been looked at for a scene already (with or without one)
    @State private var tried: Set<String> = []
    @State private var pool: [MetaPreview] = []

    /// The feed is what people are watching now: what's trending and the Top
    /// 10s where you are (from the couch server), then the most popular films
    /// and series. Only titles that really have a scene get a page.
    private func load(more: Bool = false) async {
        guard account.pro, more || items.isEmpty, !filling else { return }
        filling = true
        loading = true
        defer { loading = false; filling = false }
        if pool.isEmpty {
            struct R: Decodable { let rows: [HomeView.ServerRow] }
            let rows = (try? await Net.json(URL(string: crewURL + "/rows")!, as: R.self))?.rows ?? []
            let hot = rows.filter { $0.kind == "row" || $0.kind == "top10" }.flatMap(\.items)
            async let a = Cinemeta.shared.catalog(.movie)
            async let b = Cinemeta.shared.catalog(.series)
            let (m, t) = ((try? await a) ?? [], (try? await b) ?? [])
            var mix: [MetaPreview] = []
            for i in 0..<max(m.count, t.count) { if i < m.count { mix.append(m[i]) }; if i < t.count { mix.append(t[i]) } }
            var seen = Set<String>()
            // (a little shuffled within what's hot, so it isn't the same order every visit)
            pool = (hot.shuffled() + mix.prefix(40).shuffled() + mix.dropFirst(40)).filter { $0.id.hasPrefix("tt") && seen.insert($0.id).inserted }
        }
        var added = 0
        for m in pool where !tried.contains(m.id) {
            tried.insert(m.id)
            guard await Clips.shared.url(for: m) != nil else { continue }
            items.append(m)
            if current == nil { current = m.id }
            added += 1
            if added >= 6 { break }
        }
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
                if let g = meta.genres, !g.isEmpty {
                    Text(([meta.type == .movie ? "Movie" : "Series", meta.year].filter { !$0.isEmpty } + g.prefix(2)).joined(separator: "  ·  "))
                        .font(.footnote).foregroundStyle(.white.opacity(0.8))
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
