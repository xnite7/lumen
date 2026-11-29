// Home: one big billboard, then rows. Continue Watching and My List first,
// then what's popular, the Top 10 and a few genres. A Movies / Series switch
// at the top narrows everything, like Netflix.

import SwiftUI

struct HomeView: View {
    enum Filter: String, CaseIterable { case all = "All", movies = "Movies", series = "Series" }

    @State private var filter: Filter = .all
    @State private var featured: MetaPreview?
    struct Row: Identifiable { let title: String; let items: [MetaPreview]; var id: String { title } }
    @State private var rows: [Row] = []
    @State private var top: [MetaPreview] = []
    /// from the couch server: trending, the Top 10 where you are, what's on each service
    struct ServerRow: Decodable, Identifiable {
        let key: String
        let title: String
        let kind: String
        let items: [MetaPreview]
        var id: String { key }
    }
    @State private var extra: [ServerRow] = []
    @State private var loading = true
    @State private var failed = false
    @State private var lib = Library.shared
    @State private var scrolled = false
    @State private var bar = true
    @State private var under = false
    /// how far Home is pulled down past its top (points)
    @State private var pull: CGFloat = 0
    @State private var reloading = false
    private let refreshAt: CGFloat = 44
    private let searchAt: CGFloat = 100
    private var pullStage: Int { pull >= searchAt ? 2 : pull >= refreshAt ? 1 : 0 }
    @State private var sources = Sources.shared
    @State private var router = Router.shared
    @State private var adding = false

    var body: some View {
        if sources.any {
            catalogue
        } else {
            welcome
        }
    }

    /// No source yet: couch has nothing to show. It plays from servers you add.
    private var welcome: some View {
        VStack(spacing: 18) {
            Spacer()
            Image("Mark").resizable().scaledToFit().frame(width: 120).foregroundStyle(.white)
            Text("Add a source to start").font(.title2.weight(.bold))
            Text("couch is a player for your own media. It shows and plays what the sources you add have. It doesn't come with any.")
                .font(.subheadline).foregroundStyle(Theme.dim).multilineTextAlignment(.center)
            Spacer()
            Button { router.tab = .settings } label: { Label("Add a source", systemImage: "plus") }
                .buttonStyle(PillButton())
            Button {
                adding = true
                Task {
                    _ = try? await sources.add(demoSource)
                    adding = false
                }
            } label: { Label("Try the demo source", systemImage: "play.circle") }
                .buttonStyle(PillButton(primary: false))
                .disabled(adding)
            Text("The demo source has two open movies (Big Buck Bunny and Sintel).")
                .font(.footnote).foregroundStyle(Theme.faint).multilineTextAlignment(.center)
        }
        .padding(Theme.pad)
        .padding(.bottom, 20)
        .frame(maxWidth: 460)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.bg)
    }

    private var catalogue: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                if let f = featured {
                    Billboard(meta: f, active: !scrolled)
                } else if loading {
                    Theme.card.frame(height: 520).overlay(ProgressView())
                }
                if filter == .all, !lib.continueWatching.isEmpty {
                    Shelf(title: "Continue Watching") {
                        ForEach(lib.continueWatching, id: \.meta.id) { ContinueCard(p: $0) }
                    }
                }
                let mine = lib.myList.filter(matches)
                if !mine.isEmpty {
                    Shelf(title: "My List") { ForEach(mine) { PosterCard(meta: $0) } }
                }
                ForEach(extra) { r in
                    let items = r.items.filter(matches)
                    if r.kind == "top10", items.count >= 6 {
                        Shelf(title: r.title) {
                            ForEach(Array(items.prefix(10).enumerated()), id: \.element.id) { i, m in RankCard(rank: i + 1, meta: m) }
                        }
                    } else if r.kind != "top10", items.count >= 4 {
                        Shelf(title: r.title) { ForEach(items) { PosterCard(meta: $0) } }
                    }
                }
                // (the catalogue's own Top 10 only when the server has none for where you are)
                if !top.isEmpty, !extra.contains(where: { $0.kind == "top10" }) {
                    Shelf(title: "Top 10 \(filter == .series ? "Series" : "Movies") Today") {
                        ForEach(Array(top.prefix(10).enumerated()), id: \.element.id) { i, m in RankCard(rank: i + 1, meta: m) }
                    }
                }
                ForEach(rows) { r in
                    Shelf(title: r.title) { ForEach(r.items) { PosterCard(meta: $0) } }
                }
                if failed {
                    ContentUnavailableView {
                        Label("couldn't load", systemImage: "wifi.slash")
                    } actions: {
                        Button("Try again") { Task { await load() } }.buttonStyle(.bordered)
                    }
                }
            }
            .padding(.bottom, 30)
        }
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y } action: { old, y in
            scrolled = y > 300
            let p = max(0, -y)
            if abs(p - pull) > 0.5 { pull = p }
            let u = y > 12
            if u != under { under = u }
            // the switch gets out of the way going down, comes back going up
            if y < 120 { if !bar { bar = true } } else if y > old + 8 { if bar { bar = false } } else if y < old - 8 { if !bar { bar = true } }
        }
        // let go: a short pull reloads, a longer one opens Search
        .onScrollPhaseChange { old, new in
            guard old == .interacting, new != .interacting else { return }
            if pullStage == 2 {
                router.tab = .search
            } else if pullStage == 1, !reloading {
                reloading = true
                Task {
                    await load()
                    reloading = false
                }
            }
        }
        .background(Theme.bg)
        .ignoresSafeArea(edges: .top)
        // pulled down: the projector's beam falls on the page
        .overlay(alignment: .top) {
            ProjectorBeam(strength: min(1, Double(pull) / 80))
                .frame(height: 460)
                .opacity(pull > 2 ? 1 : 0)
                .ignoresSafeArea(edges: .top)
        }
        .overlay(alignment: .top) {
            PullPill(pull: pull, refreshAt: refreshAt, searchAt: searchAt, busy: reloading)
                .padding(.top, 52)
        }
        .sensoryFeedback(.impact(weight: .light), trigger: pullStage)
        .overlay(alignment: .top) { TopBlur(height: 70).opacity(under ? 1 : 0).animation(.easeInOut(duration: 0.25), value: under) }
        .overlay(alignment: .top) {
            // floating: no bar behind it
            HStack(spacing: 8) {
                ForEach(Filter.allCases, id: \.self) { f in
                    Button { withAnimation(.snappy) { filter = f } } label: {
                        Text(f.rawValue).font(.subheadline.weight(.semibold))
                            .padding(.horizontal, 14).padding(.vertical, 7)
                            .foregroundStyle(filter == f ? Color.black : Color.white)
                            .background { if filter == f { Capsule().fill(.white) } else { Capsule().fill(.ultraThinMaterial) } }
                    }
                    .buttonStyle(PressScale())
                    .accessibilityAddTraits(filter == f ? .isSelected : [])
                }
            }
            .padding(.top, 6)
            .opacity(bar ? 1 : 0)
            .offset(y: bar ? 0 : -50)
            .animation(.snappy, value: bar)
        }
        .toolbar(.hidden, for: .navigationBar)
        .task(id: "\(filter.rawValue)|\(sources.stamp)") { await load() }
    }

    /// The server builds these a bit at a time: ask again while it's still filling.
    private func loadServerRows() async {
        struct R: Decodable { let rows: [ServerRow]; let filling: Bool? }
        for attempt in 0..<7 {
            guard let r = try? await Net.json(URL(string: crewURL + "/rows")!, as: R.self, fresh: attempt > 0) else { return }
            if r.rows.count >= extra.count { extra = r.rows }
            guard r.filling == true else { return }
            try? await Task.sleep(for: .seconds(4))
        }
    }

    private func matches(_ m: MetaPreview) -> Bool {
        switch filter {
        case .all: true
        case .movies: m.type == .movie
        case .series: m.type == .series
        }
    }

    private func load() async {
        loading = true
        failed = false
        defer { loading = false }
        let c = Cinemeta.shared
        let kinds: [Kind] = filter == .series ? [.series] : filter == .movies ? [.movie] : [.movie, .series]
        // what your sources list comes first; the wider catalogue only when a
        // source can play any title
        let mine = await sources.listed().map { Row(title: $0.title, items: $0.items.filter(matches)) }.filter { !$0.items.isEmpty }
        guard sources.openEnded else {
            extra = []
            top = []
            rows = mine
            if featured == nil || !mine.contains(where: { $0.items.contains(featured!) }) {
                if let pick = mine.first?.items.randomElement() { featured = pick }
            }
            return
        }
        Task { await loadServerRows() }
        do {
            async let topMovies = c.catalog(.movie)
            async let topSeries = c.catalog(.series)
            let (tm, ts) = try await (topMovies, topSeries)
            top = filter == .series ? ts : tm
            // the billboard: something popular with good art, a new pick each visit
            let pool = (kinds.contains(.movie) ? Array(tm.prefix(8)) : []) + (kinds.contains(.series) ? Array(ts.prefix(8)) : [])
            if featured == nil || !matches(featured!) { featured = pool.randomElement() }

            var out: [Row] = mine
            if kinds.contains(.series) { out.append(Row(title: "Popular Series", items: Array(ts.dropFirst(filter == .series ? 10 : 0)))) }
            if kinds.contains(.movie) { out.append(Row(title: "Popular Movies", items: Array(tm.dropFirst(filter == .series ? 0 : 10)))) }
            for k in kinds {
                if let best = try? await c.catalog(k, "imdbRating") { out.append(Row(title: "Best Rated \(k.label)", items: best)) }
            }
            // this year's (and, early in a year, last year's)
            let y = Calendar.current.component(.year, from: .now)
            for k in kinds {
                if let fresh = try? await c.catalog(k, "year", genre: String(y)), fresh.count >= 6 {
                    out.insert(Row(title: "New \(k.label) of \(y)", items: fresh), at: min(out.count, mine.count + 1))
                } else if let last = try? await c.catalog(k, "year", genre: String(y - 1)), !last.isEmpty {
                    out.insert(Row(title: "\(k.label) of \(y - 1)", items: last), at: min(out.count, mine.count + 1))
                }
            }
            rows = out
            let genres = ["Action", "Comedy", "Thriller", "Animation", "Sci-Fi", "Horror", "Romance", "Documentary"]
            for g in genres {
                let k = kinds.count == 1 ? kinds[0] : (["Animation", "Documentary"].contains(g) ? Kind.series : .movie)
                if let l = try? await c.catalog(k, "top", genre: g), !l.isEmpty { rows.append(Row(title: "\(g) \(k.label)", items: l)) }
            }
        } catch {
            if rows.isEmpty { failed = true }
        }
    }
}

/// The big artwork at the top: backdrop (or a muted scene clip with Pro),
/// the title's logo, genres, Play and My List.
struct Billboard: View {
    let meta: MetaPreview
    var active = true
    @State private var lib = Library.shared
    @State private var playback = Playback.shared
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let h: CGFloat = size == .regular ? 640 : 560
        ZStack(alignment: .bottom) {
            // the artwork fills the space without widening the page
            Color.clear
                .frame(maxWidth: .infinity)
                .frame(height: h)
                .overlay { ClipBackdrop(meta: meta, active: active) }
                .clipped()
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black.opacity(0.85), location: 0.1), .init(color: .black, location: 0.18)],
                                     startPoint: .top, endPoint: .bottom))
                .bottomFade(0.55)
                .overlay(LinearGradient(colors: [.black.opacity(0.5), .clear], startPoint: .top, endPoint: .init(x: 0.5, y: 0.25)))
            VStack(spacing: 14) {
                NavigationLink(value: meta) {
                    TitleLogo(meta: meta, maxHeight: size == .regular ? 130 : 100, maxWidth: size == .regular ? 380 : 270)
                }
                if let g = meta.genres, !g.isEmpty {
                    Text(g.prefix(3).joined(separator: "  ·  ")).font(.meta).foregroundStyle(.white.opacity(0.85))
                }
                HStack(spacing: 10) {
                    Button {
                        Task {
                            if let m = try? await Cinemeta.shared.meta(meta.type, meta.id) { await playback.play(m) }
                        }
                    } label: {
                        Label(lib.resume(meta.id) != nil ? "Resume" : "Play", systemImage: "play.fill")
                    }
                    .buttonStyle(PillButton())
                    Button {
                        withAnimation(.snappy) { lib.toggleList(meta) }
                    } label: {
                        Label("My List", systemImage: lib.inList(meta.id) ? "checkmark" : "plus")
                            .contentTransition(.symbolEffect(.replace))
                    }
                    .buttonStyle(PillButton(primary: false))
                }
                .frame(maxWidth: 420)
                .padding(.horizontal, Theme.pad)
            }
            .padding(.bottom, 8)
        }
        .frame(height: h)
    }
}

/// What a pull on Home will do when you let go: a ring that fills to
/// "reload", then on to a blue "Search" pill.
struct PullPill: View {
    let pull: CGFloat
    let refreshAt: CGFloat
    let searchAt: CGFloat
    var busy = false

    var body: some View {
        let stage = pull >= searchAt ? 2 : pull >= refreshAt ? 1 : 0
        let toRefresh = min(1, max(0, pull / refreshAt))
        let toSearch = min(1, max(0, (pull - refreshAt) / (searchAt - refreshAt)))
        HStack(spacing: 8) {
            ZStack {
                if stage < 2 {
                    Circle().stroke(.white.opacity(0.18), lineWidth: 2.5)
                    Circle().trim(from: 0, to: stage == 0 ? toRefresh : 1).stroke(.white, style: StrokeStyle(lineWidth: 2.5, lineCap: .round)).rotationEffect(.degrees(-90))
                    if stage == 1 {
                        Circle().trim(from: 0, to: toSearch).stroke(Color.blue, style: StrokeStyle(lineWidth: 2.5, lineCap: .round)).rotationEffect(.degrees(-90))
                    }
                }
                Image(systemName: stage == 0 ? "arrow.clockwise" : "magnifyingglass")
                    .font(.system(size: 14, weight: .bold))
                    .contentTransition(.symbolEffect(.replace))
                    .rotationEffect(.degrees(stage == 0 ? Double(toRefresh) * 180 : 0))
            }
            .frame(width: 34, height: 34)
            if stage == 2 { Text("Search").font(.subheadline.weight(.semibold)).transition(.opacity.combined(with: .scale(scale: 0.8, anchor: .leading))) }
        }
        .padding(.horizontal, stage == 2 ? 14 : 4)
        .padding(.vertical, 4)
        .foregroundStyle(.white)
        .background {
            if stage == 2 { Capsule().fill(Color.blue) } else { Capsule().fill(.ultraThinMaterial) }
        }
        .scaleEffect(0.6 + 0.4 * min(1, pull / 30))
        .opacity(busy ? 1 : min(1, Double(pull) / 18))
        .overlay { if busy, pull < 4 { ProgressView().tint(.white) } }
        .animation(.spring(duration: 0.3, bounce: 0.3), value: stage)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
