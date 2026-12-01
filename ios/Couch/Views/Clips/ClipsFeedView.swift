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
                if loading { ProgressView() } else {
                    ContentUnavailableView("No clips right now", systemImage: "film", description: Text("Try again in a little while."))
                }
            } else {
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 0) {
                        ForEach(items) { m in
                            ReelPage(meta: m, active: current == m.id && router.tab == .play && router.clips.isEmpty)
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
            ToolbarItem(placement: .topBarLeading) { Text("Clips").font(.title2.weight(.bold)) }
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

    private func load(more: Bool = false) async {
        guard account.pro, more || items.isEmpty else { return }
        loading = true
        defer { loading = false }
        struct Feed: Decodable { let ids: [String] }
        guard let tok = await account.token() else { return }
        var r = URLRequest(url: URL(string: crewURL + "/v1/game/feed")!)
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        r.cachePolicy = .reloadIgnoringLocalCacheData
        guard let (d, _) = try? await Net.session.data(for: r), let feed = try? JSONDecoder().decode(Feed.self, from: d) else { return }
        let have = Set(items.map(\.id))
        // a few at a time, in order (each needs its name and art)
        for id in feed.ids where !have.contains(id) {
            let m: MetaDetail?
            if let film = try? await Cinemeta.shared.meta(.movie, id) { m = film } else { m = try? await Cinemeta.shared.meta(.series, id) }
            guard let m, !items.contains(where: { $0.id == m.id }) else { continue }
            items.append(m.preview)
            if current == nil { current = m.id }
            if items.count - have.count >= 12 { break }
        }
    }
}

/// One clip: the scene, whole, over a soft wash of the title's art.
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
            // the art, blurred, fills what the scene doesn't
            Color.clear.overlay { Art(url: meta.posterURL).blur(radius: 40).overlay(Color.black.opacity(0.55)) }.clipped()
            ZStack {
                Art(url: meta.backdropURL, fallback: meta.posterURL, mode: .fit)
                if let url {
                    LoopingVideo(url: url, active: active, playing: $playing, muted: !sound.on, fill: false)
                        .opacity(playing ? 1 : 0)
                        .animation(.easeInOut(duration: 0.4), value: playing)
                }
            }
            .aspectRatio(16 / 9, contentMode: .fit)
            .frame(maxWidth: .infinity)
            .onTapGesture { sound.on.toggle() }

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
