// Home: one big billboard, then rows. Continue Watching and My List first,
// then what's popular, the Top 10 and a few genres. A Movies / Series switch
// at the top narrows everything, like Netflix.

import SwiftUI
import TipKit

struct HomeView: View {
    enum Filter: String, CaseIterable { case all = "All", movies = "Movies", series = "Series" }

    @State private var filter: Filter = .all
    /// who you watch with most, and what the two of you would both like
    @State private var buddy: Buddy?
    @State private var duo: [MetaPreview] = []
    /// titles with a scene to play, for the preview row
    @State private var scenes: [MetaPreview] = []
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
        var service: String?
        var logo: String?
        var id: String { key }
    }
    @State private var extra: [ServerRow] = []
    @State private var arabicStore = ArabicStore.shared
    @State private var landing = LandingState.shared
    @State private var loading = true
    @State private var failed = false
    @State private var lib = Library.shared
    @State private var scrolled = false
    @State private var bar = true
    /// how far the chips are out (1) or folded into the bar (0), following the scroll
    /// (kept outside Home's own state: it changes every frame of a scroll, and only the chips should redraw for it)
    @State private var fold = ChipsFold()
    @State private var under = false
    /// how far Home is pulled down past its top (points)
    @State private var pull: CGFloat = 0
    private let searchAt: CGFloat = 78
    private var pullStage: Int { pull >= searchAt ? 1 : 0 }
    @State private var sources = Sources.shared
    @State private var router = Router.shared
    @State private var adding = false
    /// what friends (and, for couchers, the crew) said lately
    @State private var said: [Said] = []
    /// the streaming service picked in "Streaming on"
    @State private var service = ""
    /// Search, afloat over Home: the bar at the top is the field, results under it
    @State private var floating = false
    @State private var words = ""
    @FocusState private var typing: Bool
    /// rows with a point of view (three a day) and their titles
    @State private var themed: [(Themed, [MetaPreview])] = []
    /// series on your list you haven't started: the show and its first episode
    @State private var fresh: [(MetaDetail, Episode)] = []
    /// picked for you, from what you watched last
    @State private var forYou: [MetaPreview] = []
    /// "Because you watched X": the title, and more like it
    @State private var because: [(MetaPreview, [MetaPreview])] = []
    /// the first row of the collection Home leads into
    @State private var lead: [MetaPreview] = []

    /// The rows as they'll be shown, with a title that was in the row (or two) just above left out of the next:
    /// the same poster twice in one screenful reads as a mistake. (A row that would be left too thin keeps what it had.)
    private func spread() -> (plain: [[MetaPreview]], mood: [[MetaPreview]]) {
        var plain: [[MetaPreview]] = [], mood: [[MetaPreview]] = []
        var recent: [Set<String>] = []
        func fresh(_ items: [MetaPreview]) -> [MetaPreview] {
            let seen = recent.suffix(2).reduce(into: Set<String>()) { $0.formUnion($1) }
            let kept = items.filter { !seen.contains($0.id) }
            let out = kept.count >= 5 ? kept : items
            recent.append(Set(out.prefix(12).map(\.id)))
            return out
        }
        for (n, r) in rows.enumerated() {
            plain.append(fresh(r.items))
            if n < themed.count { mood.append(fresh(themed[n].1.filter(matches))) }
        }
        return (plain, mood)
    }

    var body: some View {
        if sources.any {
            // (as the launch lands: the page settles in from a touch bigger, out of the dark)
            catalogue
                .scaleEffect(landing.landed ? 1 : 1.04)
                .opacity(landing.landed ? 1 : 0)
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
            Button { router.settings = true } label: { Label("Add a source", systemImage: "plus") }
                .buttonStyle(PillButton())
        }
        .padding(Theme.pad)
        .padding(.bottom, 20)
        .frame(maxWidth: 460)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.bg)
    }

    private var catalogue: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                // (room above the billboard, so the bar and the chips sit on the page and not on the artwork)
                Color.clear.frame(height: 112).padding(.bottom, -20)
                    // The page starts at the very top of the screen, under the clock. It gets there by being pulled up by
                    // exactly the status bar's height, and NOT by having the scroll view ignore the safe area: while a
                    // title's page shrinks back to its poster, iOS shows this screen with its safe area respected, and a
                    // scroll view that ignores it sat a status bar lower for that moment, then jumped back.
                    .padding(.top, -Screen.top)
                if let f = featured {
                    Billboard(meta: f, active: !scrolled, pull: pull)
                        .padding(.bottom, 6)
                } else if loading {
                    Theme.card.frame(height: 520).overlay(CouchLoader())
                }
                if filter == .all, !lib.continueWatching.isEmpty {
                    Shelf(title: "Continue Watching", snap: true) {
                        ForEach(lib.continueWatching, id: \.meta.id) { ContinueCard(p: $0) }
                    }
                }
                let talk = said.filter { $0.isGame ? filter == .all : matches($0.title) }
                if !talk.isEmpty {
                    Shelf(title: "Activities") {
                        ForEach(talk.prefix(20)) { a in ActivityLink(said: a) }
                    }
                }
                // for the two of you: what you and the person you watch with most would both like
                if let b = buddy, filter == .all, duo.count >= 5 {
                    Shelf(title: "For you and \(b.name)") { ForEach(duo) { PosterCard(meta: $0) } }
                }
                let mine = lib.myList.filter(matches)
                if !mine.isEmpty {
                    Shelf(title: "My List") { ForEach(mine) { PosterCard(meta: $0) } }
                }
                // the shows you saved and never started: one tap from episode one
                if filter != .movies, !fresh.isEmpty {
                    Shelf(title: "Start Watching", snap: true) {
                        ForEach(fresh, id: \.0.id) { FreshStartCard(detail: $0.0, first: $0.1) }
                    }
                }
                let services = extra.filter { $0.kind == "service" && $0.items.filter(matches).count >= 4 }
                ForEach(extra.filter { $0.kind != "service" }) { r in
                    let items = r.items.filter(matches)
                    if r.kind == "top10", items.count >= 6 {
                        Shelf(title: r.title) {
                            ForEach(Array(items.prefix(10).enumerated()), id: \.element.id) { i, m in RankCard(rank: i + 1, meta: m) }
                        }
                    } else if r.kind != "top10", items.count >= 4 {
                        Shelf(title: r.title) { ForEach(items) { PosterCard(meta: $0) } }
                    }
                    // more like what you watched, after the second of these rows (so it never sits beside another row that stands out)
                    let plain = extra.filter { $0.kind != "service" }
                    if r.id == (plain.count > 1 ? plain[1].id : plain.last?.id) {
                        let picks = forYou.filter(matches)
                        if picks.count >= 4 {
                            Shelf(title: "We Think You'll Love These", symbol: "hand.thumbsup.fill", tint: GameTint.green, snap: true) { ForEach(picks) { WideCard(meta: $0) } }
                        }
                    }
                    // a sign for Clips after the first of these rows
                    if r.id == extra.first(where: { $0.kind != "service" })?.id, router.scenes {
                        PromoCard(video: "promo-clips", eyebrow: nil, title: "Can't pick?\nFlick.", words: "Famous scenes, one swipe after another.",
                                  button: "Watch Clips", symbol: "play.rectangle.on.rectangle.fill") { router.tab = .play }
                    }
                }
                if !services.isEmpty {
                    let on = services.first { $0.key == service } ?? services[0]
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Streaming on").font(.rowTitle).padding(.horizontal, Theme.pad)
                        // pick a service by its logo; its titles are the row under it
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 10) {
                                ForEach(services) { sv in
                                    Button { withAnimation(.snappy) { service = sv.key } } label: {
                                        ServiceLogo(name: sv.service ?? sv.title, logo: sv.logo, on: sv.key == on.key)
                                    }
                                    .buttonStyle(PressScale())
                                    .accessibilityLabel(sv.service ?? sv.title)
                                    .accessibilityAddTraits(sv.key == on.key ? .isSelected : [])
                                }
                            }
                            .padding(.horizontal, Theme.pad)
                        }
                        .sensoryFeedback(.selection, trigger: service)
                        ScrollView(.horizontal, showsIndicators: false) {
                            LazyHStack(spacing: 8) { ForEach(on.items.filter(matches)) { PosterCard(meta: $0) } }
                                .padding(.horizontal, Theme.row)
                                .scrollTargetLayout()
                        }
                        .scrollTargetBehavior(.viewAligned)
                        .scrollClipDisabled()
                        .id(on.key)
                    }
                }
                // scenes to sample: a screen playing the picked title's scene, the rest to pick from
                // (titles known to have a scene: what's trending this week is too new to have any)
                if scenes.count >= 4, filter == .all {
                    PreviewRow(title: "Watch a Scene", items: scenes)
                }
                // (the catalogue's own Top 10 only when the server has none for where you are)
                if !top.isEmpty, !extra.contains(where: { $0.kind == "top10" }) {
                    Shelf(title: "Top 10 \(filter == .series ? "TV Shows" : "Movies") Today") {
                        ForEach(Array(top.prefix(10).enumerated()), id: \.element.id) { i, m in RankCard(rank: i + 1, meta: m) }
                    }
                }
                let apart = spread()
                ForEach(Array(rows.enumerated()), id: \.element.id) { n, r in
                    // Arabic: its collections as posters (high up once you watch Arabic, further down until then),
                    // and the more you watch, a row or three of it besides
                    if n == (arabicStore.watched >= 3 ? 0 : 3), sources.openEnded, !arabicStore.all.isEmpty {
                        Shelf(title: "Arabic") { ForEach(arabicStore.ordered) { ArabicCard(c: $0) } }
                        ForEach(arabicStore.extraRows.filter { $0.items.contains(where: matches) }, id: \.title) { x in
                            Shelf(title: x.title) { ForEach(x.items.filter(matches)) { PosterCard(meta: $0) } }
                        }
                    }
                    Shelf(title: r.title) { ForEach(n < apart.plain.count ? apart.plain[n] : r.items) { PosterCard(meta: $0) } }
                    // between the plain rows: a row with a point of view, and the sign for the game
                    if n < themed.count, sources.openEnded {
                        let t = themed[n]
                        let items = n < apart.mood.count ? apart.mood[n] : t.1.filter(matches)
                        if items.count >= 4 {
                            Shelf(title: t.0.title, symbol: t.0.symbol, tint: t.0.tint, snap: false) {
                                // (one of them tall, for a change of pace; never right beside another row that stands out)
                                ForEach(items) { m in if n == 2 { TallCard(meta: m) } else { PosterCard(meta: m) } }
                            }
                        }
                    }
                    // a collection's own row: its card first, then some of what's in it
                    if n == 0, sources.openEnded, let c = Collection.current.last, !lead.isEmpty, filter != .movies || c.key != "anime" {
                        Shelf(title: c.name) {
                            CollectionCard(collection: c)
                            ForEach(lead.filter(matches)) { PosterCard(meta: $0) }
                        }
                    }
                    // because you watched…, further down, one at a time
                    if sources.openEnded, n == 1 || n == 4, (n == 1 ? 0 : 1) < because.count {
                        let b = because[n == 1 ? 0 : 1]
                        let like = b.1.filter(matches)
                        if like.count >= 4 {
                            Shelf(title: "Because you watched \(b.0.name)") { ForEach(like) { PosterCard(meta: $0) } }
                        }
                    }
                    if n == 2, router.scenes {
                        PromoCard(video: "promo-game", eyebrow: nil, title: "Five scenes.\nFive seconds.", words: "Name the film before your friends do.",
                                  button: "Play Today's Five", symbol: "gamecontroller.fill") { router.tab = .play; router.clips.append(Page.game) }
                    }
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
            // at Christmas, a little snow at the very top (it stops once you're further down, or somewhere else)
            .overlay(alignment: .top) {
                if Season.christmas, filter == .all { Snow(on: !under && router.tab == .home && landing.landed).padding(.top, -Screen.top) }
            }
        }
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y + $0.contentInsets.top } action: { old, y in
            scrolled = y > 300
            let p = max(0, -y)
            if abs(p - pull) > 0.5 { pull = p }
            let u = y > 50
            if u != under { under = u }
            // the chips: there at the top of the page; further down they leave as you scroll on and come back as soon as you scroll up a little
            // (Netflix: they follow your finger, folding up into the bar as you scroll down and unfolding as you scroll back,
            // not on a timer; at rest they settle whichever way they were going)
            let d = y - old
            var r = y < 4 ? 1 : fold.reveal - d / 58
            r = min(1, max(0, r))
            if abs(r - fold.reveal) > 0.001 { fold.reveal = r }
            let show = r > 0.5
            if show != bar { bar = show }
        }
        // let go past the mark: Search opens (Home loads by itself; there's nothing to "refresh")
        .onScrollPhaseChange { old, new in
            if new == .idle, fold.reveal > 0, fold.reveal < 1 { withAnimation(.snappy(duration: 0.25)) { fold.reveal = fold.reveal > 0.4 ? 1 : 0 } }
            guard old == .interacting, new != .interacting, pullStage == 1 else { return }
            openSearch()
        }
        .background(Theme.bg.ignoresSafeArea())
        // the Clips tab's first scenes, fetched while you look around here (it opens on a picture, not black)
        .task {
            try? await Task.sleep(for: .seconds(3))
            if Account.shared.pro { await ClipsFeedView.Kept.warm() }
        }
        // (the tab bar steps away while you search)
        .onChange(of: floating) { _, f in Router.shared.hush = f }
        .sensoryFeedback(.impact(weight: .medium), trigger: pullStage)
        // Search afloat: Home blurs behind, results come up under the same bar
        .overlay {
            if floating {
                ZStack(alignment: .top) {
                    Rectangle().fill(.ultraThinMaterial).overlay(Theme.bg.opacity(0.55)).ignoresSafeArea()
                        .onTapGesture { typing = false }
                    SearchView(afloat: $words)
                        .padding(.top, 66)
                        // scrolling it is just scrolling; only the results pulled well past their top means "done searching"
                        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top < -120 } action: { _, far in
                            if far { closeSearch() }
                        }
                }
                .transition(.opacity)
            }
        }
        // the bar is always there (couch's mark, Search, the bell); the chips sit under it at the
        // top of the page and lift away as it scrolls
        .overlay(alignment: .top) {
            VStack(spacing: 0) {
                headBar
                if !floating {
                    // (they fold up under the bar as it scrolls: sliding up, fading, the bar getting shorter with them)
                    FoldingChips(fold: fold) { chips }
                }
            }
            // (one sheet of blur behind the bar and the chips, there once the page has moved under them)
            .background {
                // (a deep blur with no grey in it; only a little dark so the white words read)
                // (always there, like Netflix's: the page's own colours, blurred deep and a bit richer, show through)
                // (nothing at the very top of the page; once it's scrolled 50pt, the blur comes in)
                ClearBlur(radius: 30, vivid: 1.15)
                    .overlay(Color.black.opacity(0.46))
                    .ignoresSafeArea(edges: .top)
                    .opacity(under && !floating ? 1 : 0)
                    .animation(.easeInOut(duration: 0.25), value: under)
            }
            .animation(.snappy(duration: 0.3), value: bar)
        }
        .toolbar(.hidden, for: .navigationBar)
        .task(id: "\(filter.rawValue)|\(sources.stamp)") { await load() }
        .task(id: Account.shared.personId ?? "") { said = await Crew.shared.said() }
        .task(id: Account.shared.personId ?? "") {
            guard let b = await Crew.shared.buddies().first, !b.together.isEmpty else { buddy = nil; duo = []; return }
            let picks = await TogetherTaste.picks(with: b)
            buddy = b; duo = picks
        }
        .task(id: sources.stamp) { await loadExtras() }
    }

    /// Series / Movies / New & Hot / Categories: under the bar while the page is at its top.
    private var chips: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                // Series / Movies narrow the page (tap again for everything)
                ForEach([Filter.series, .movies], id: \.self) { f in
                    Button { withAnimation(.snappy) { filter = filter == f ? .all : f } } label: {
                        chip(f.rawValue, on: filter == f)
                    }
                    .buttonStyle(PressScale())
                    .accessibilityAddTraits(filter == f ? .isSelected : [])
                }
                // collections (a seasonal one only in its season)
                ForEach(Collection.current) { c in
                    NavigationLink(value: Page.collection(c.key)) { chip(c.chip, on: false) }.buttonStyle(PressScale())
                }
                NavigationLink(value: Page.newHot) { chip("New & Hot", on: false) }.buttonStyle(PressScale())
                Menu {
                    ForEach(genreList, id: \.self) { g in
                        Button(g) { router.home.append(Page.category(g)) }
                    }
                } label: {
                    HStack(spacing: 5) {
                        Text("Categories")
                        Image(systemName: "chevron.down").font(.system(size: 10, weight: .bold))
                    }
                    .font(.system(size: 15, weight: .semibold))
                    .padding(.horizontal, 16).frame(height: 44)
                    .foregroundStyle(.white)
                    .glass(RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
            }
            .padding(.horizontal, 12)
        }
        .frame(height: 44)
        .padding(.top, 0).padding(.bottom, 12)
        // (pulling down for Search: they make way)
        .opacity(1 - min(1, Double(pull / searchAt) * 2.2))
    }

    private func chip(_ text: String, on: Bool) -> some View {
        Text(text).font(.system(size: 15, weight: .semibold))
            .padding(.horizontal, 16).frame(height: 44)
            .foregroundStyle(on ? Color.black : Color.white)
            // (glass: the page bends and shines through it; the one that's on is glass lit white)
            .glass(RoundedRectangle(cornerRadius: 10, style: .continuous), tint: on ? Color.white.opacity(0.92) : nil)
    }

    /// couch's mark, or at Christmas the bauble hanging there
    @ViewBuilder private var mark: some View {
        if Season.christmas {
            HangingMark(on: !under && router.tab == .home)
        } else {
            Image("Mark").resizable().scaledToFit().frame(width: 28, height: 28).foregroundStyle(.white)
        }
    }

    /// The bar: couch's mark and the page's name on the left; Search and
    /// what's new for you on the right. Pulling Home down pulls the Search
    /// button open into a search bar across the top; let go once it's full
    /// (or tap it) and Search opens, the same bar now the field.
    private var headBar: some View {
        let p = floating ? 1 : min(1, max(0, pull / searchAt))
        let ready = !floating && pull >= searchAt
        // (eases in: slow to start, then it opens out)
        let e = p * p * (3 - 2 * p)
        // (opened out, with the chips showing: everything on the bar a touch bigger)
        let open = bar && !floating
        let big: CGFloat = open ? 1.16 : 1
        return GeometryReader { g in
            let full = max(44, g.size.width - 32)
            // the bell gives its place to the bar as it opens
            let bell: CGFloat = 50 * (1 - e)
            ZStack(alignment: .topTrailing) {
                HStack(spacing: 10) {
                    mark.opacity(landing.markIn ? 1 : 0)
                    Text(filter == .all ? "Home" : filter.rawValue).font(.system(size: 22, weight: .bold))
                        .opacity(landing.landed ? 1 : 0)
                        .offset(x: landing.landed ? 0 : -10)
                    Spacer()
                }
                .frame(height: 44)
                // (where the mark is, for the launch to land its own on: drawn 'big' times its size from the leading edge)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { r0 in
                    // (before the launch lands, the whole page is drawn 4% bigger about the screen's middle: measure
                    // where the mark will be once it's settled, not where it is in that bigger page)
                    let k: CGFloat = landing.landed ? 1 : 1.04
                    let c = CGPoint(x: Screen.bounds.midX, y: Screen.bounds.midY)
                    let r = CGRect(x: c.x + (r0.minX - c.x) / k, y: c.y + (r0.minY - c.y) / k, width: r0.width / k, height: r0.height / k)
                    let s = (Season.christmas ? HangingMark.ball : 28) * big
                    let low = Season.christmas ? HangingMark.down * big : 0
                    Landing.mark = CGRect(x: r.minX, y: r.midY + low - s / 2, width: s, height: s)
                }
                .scaleEffect(big, anchor: .leading)
                .padding(.leading, open ? 18 : 14)
                .opacity(1 - min(1, Double(p) * 2.2))
                .accessibilityHidden(floating)

                HStack(spacing: 0) {
                    HStack(spacing: 9) {
                        Image(systemName: "magnifyingglass").font(.system(size: 21, weight: .regular))
                            .frame(width: 22)
                            .scaleEffect(e > 0 ? 0.86 : big)
                            .symbolEffect(.bounce, value: ready)
                        if floating {
                            // the same bar, now the field
                            TextField("Search movies, series, people", text: $words)
                                .focused($typing)
                                .font(.subheadline)
                                .submitLabel(.search)
                                .autocorrectionDisabled()
                                .textInputAutocapitalization(.never)
                            Button { closeSearch() } label: {
                                Image(systemName: "xmark.circle.fill").font(.system(size: 18)).foregroundStyle(.white.opacity(0.6))
                            }
                            .accessibilityLabel("Close search")
                        } else if p > 0.3 {
                            Text(ready ? "Let go to search" : "Search movies, series, people")
                                .font(.subheadline.weight(ready ? .semibold : .regular))
                                .lineLimit(1)
                                .opacity(ready ? 1 : Double((p - 0.3) / 0.7) * 0.75)
                                .contentTransition(.opacity)
                            Spacer(minLength: 0)
                        }
                    }
                    .padding(.horizontal, 12 + 2 * e)
                    .frame(width: 44 + (full - bell - 44) * e, height: 44 + 2 * e, alignment: .leading)
                    .clipped()
                    // (a plain icon at rest; it grows a field around itself as it opens)
                    .background {
                        Capsule().fill(.ultraThinMaterial).environment(\.colorScheme, .dark)
                            .overlay(Capsule().fill(.white.opacity(ready ? 0.22 : 0.06)))
                            .opacity(Double(min(1, e * 4)))
                    }
                    .contentShape(Capsule())
                    .onTapGesture { if !floating { openSearch() } }
                    .popoverTip(PullToSearchTip(), arrowEdge: .top)
                    .accessibilityLabel("Search")
                    .accessibilityAddTraits(floating ? [] : .isButton)

                    if !floating {
                        Button { router.home.append(Page.notifications) } label: {
                            Image(systemName: "bell").font(.system(size: 21, weight: .regular)).frame(width: 44, height: 44)
                                .scaleEffect(big)
                                .overlay(alignment: .topTrailing) {
                                    let n = Friends.shared.incoming.count + Crew.shared.parties.filter { $0.mine == nil }.count
                                    if n > 0 {
                                        Text("\(n)").font(.caption2.weight(.bold)).padding(.horizontal, 5).frame(minWidth: 18, minHeight: 18)
                                            .background(GameTint.red, in: Capsule())
                                    }
                                }
                                .contentShape(Circle())
                        }
                        .buttonStyle(PressScale())
                        .accessibilityLabel("Notifications")
                        .padding(.leading, 6 * (1 - e))
                        .frame(width: bell, alignment: .trailing)
                        .opacity(1 - Double(e))
                        .clipped()
                    }
                }
                .padding(.trailing, open ? 16 : 12)
            }
            .foregroundStyle(.white)
            .padding(.top, open ? 3 : 1)
        }
        .frame(height: open ? 58 : 50)
        // (the strip takes every tap on it, so nothing behind the bar can be pressed through it)
        .contentShape(Rectangle())
        .onTapGesture {}
    }

    /// Search opens where you are: the bar stays put and becomes the field.
    private func openSearch() {
        PullToSearchTip().invalidate(reason: .actionPerformed)
        withAnimation(.snappy(duration: 0.3)) { floating = true }
        typing = true
    }
    private func closeSearch() {
        typing = false
        withAnimation(.snappy(duration: 0.3)) { floating = false }
        words = ""
    }

    /// The rows of Home's own making: the ones with a point of view, the
    /// series you saved and never started, and the picks from what you watched.
    private func loadExtras() async {
        if scenes.isEmpty, Account.shared.pro, router.scenes { scenes = await sceneTitles() }
        guard sources.openEnded else {
            themed = []; fresh = []; forYou = []; because = []
            return
        }
        // never started: series on My List with no spot and nothing watched (the newest saves first)
        let waiting = lib.myList.filter { m in m.type == .series && m.id.hasPrefix("tt") && lib.resume(m.id) == nil && !lib.hasSeen(m) }.prefix(8)
        var starts: [(MetaDetail, Episode)] = []
        for m in waiting {
            guard let d = try? await Cinemeta.shared.meta(.series, m.id), let s = d.seasons.first(where: { $0 > 0 }),
                  let e = d.episodes(s).first, e.isOut else { continue }
            starts.append((d, e))
        }
        fresh = starts
        // for you: more like the last few things you watched or saved
        var seeds: [MetaPreview] = []
        var have = Set<String>()
        for m in lib.continueWatching.map(\.meta) + lib.myList where have.insert(m.id).inserted && seeds.count < 3 { seeds.append(m) }
        var picks: [MetaPreview] = []
        var seen = Set(lib.myList.map(\.id)).union(lib.continueWatching.map(\.meta.id))
        for m in seeds {
            guard let d = try? await Cinemeta.shared.meta(m.type, m.id) else { continue }
            for x in await Cinemeta.shared.similar(d).prefix(8) where seen.insert(x.id).inserted { picks.append(x) }
        }
        forYou = Array(picks.shuffled().prefix(14))
        // because you watched…: one row each for the last two things you actually watched
        var rowsFor: [(MetaPreview, [MetaPreview])] = []
        var shown = seen.union(picks.map(\.id))
        for w in History.shared.recent(6) where rowsFor.count < 2 {
            guard let d = try? await Cinemeta.shared.meta(w.type, w.id) else { continue }
            let like = await Cinemeta.shared.similar(d).filter { !$0.unreleased && shown.insert($0.id).inserted }
            if like.count >= 5 { rowsFor.append((d.preview, Array(like.prefix(14)))) }
        }
        because = rowsFor
        if let c = Collection.current.last, let r = c.rows.first { lead = await Themed.resolve(key: "\(c.key)|\(r.0)", names: r.1) }
        var out: [(Themed, [MetaPreview])] = []
        for t in Themed.today {
            let items = await t.items()
            if items.count >= 5 { out.append((t, items)); themed = out }
        }
    }

    /// Titles that have a scene: the ones Clips has already found (kept on the phone), and if those
    /// are few, some of the films the scenes game uses.
    private func sceneTitles() async -> [MetaPreview] {
        // the films the scenes game uses come first: that list is hand-picked, so each one's scene is known to be its own.
        // (what Clips has merely found goes after, and only films old enough for their scenes to have been looked at)
        let old = Calendar.current.component(.year, from: .now) - 2
        var out: [MetaPreview] = []
        let found = ClipsFeedView.Kept.good().filter { !$0.unreleased && (Int($0.year) ?? 9999) <= old }.shuffled()
        if let tok = await Account.shared.token() {
            var r = URLRequest(url: URL(string: crewURL + "/v1/game/feed")!)
            r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
            struct F: Decodable { let ids: [String] }
            if let (d, _) = try? await Net.session.data(for: r), let f = try? JSONDecoder().decode(F.self, from: d) {
                let have = Set(out.map(\.id))
                await withTaskGroup(of: MetaPreview?.self) { g in
                    for id in f.ids.filter({ !have.contains($0) }).prefix(12) { g.addTask { (try? await Cinemeta.shared.meta(.movie, id))?.preview } }
                    for await m in g { if let m { out.append(m) } }
                }
            }
        }
        let have = Set(out.map(\.id))
        out.shuffle()
        out += found.filter { !have.contains($0.id) }
        return Array(out.prefix(12))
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
        Task { await arabicStore.load() }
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
    /// how far Home is pulled down: the artwork stays at the top and grows, dimming a little
    var pull: CGFloat = 0
    @State private var lib = Library.shared
    @State private var playback = Playback.shared
    @State private var mood: String?
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        // (never taller than most of the window: iPhone Duo's inner display, or an iPad, held sideways)
        let h: CGFloat = min(size == .regular ? 600 : 522, max(380, Screen.bounds.height * 0.8))
        ZStack(alignment: .bottom) {
            // the artwork fills the space without widening the page; a tap anywhere on it opens the title,
            // and the card grows out of (and closes back into) the whole billboard
            TitleLink(meta, wide: true) {
            Color.clear
                .frame(maxWidth: .infinity)
                .frame(height: h)
                .contentShape(Rectangle())
                .overlay(alignment: .bottom) {
                    ClipBackdrop(meta: meta, active: active)
                        .frame(height: h + pull)
                        .clipped()
                        .overlay(Color.black.opacity(0.4 * min(1, Double(pull) / 78)))
                        .footBlur(0.42)
                        .overlay(Grain())
                        .overlay(LinearGradient(colors: [.black.opacity(0.5), .clear], startPoint: .top, endPoint: .init(x: 0.5, y: 0.25)))
                        .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black.opacity(0.55), location: 0.09), .init(color: .black.opacity(0.9), location: 0.18), .init(color: .black, location: 0.26)],
                                             startPoint: .top, endPoint: .bottom))
                }
            }
            .buttonStyle(.plain)
            ClipSoundButton()
                .padding(.trailing, 14).padding(.bottom, 190)
                .frame(maxWidth: .infinity, alignment: .trailing)
            VStack(spacing: 12) {
                VStack(spacing: 6) {
                    // (taps go through to the artwork's link)
                    TitleLogo(meta: meta, maxHeight: size == .regular ? 130 : 100, maxWidth: size == .regular ? 380 : 270)
                        .allowsHitTesting(false)
                    // Movie or Series (bold), its mood, then what kind
                    (Text(meta.type == .movie ? "Movie" : "Series").fontWeight(.bold).foregroundStyle(.white)
                     + Text((([mood].compactMap { $0 }) + (meta.genres ?? []).prefix(2)).map { "  ·  " + $0 }.joined()).foregroundStyle(.white.opacity(0.82)))
                        .font(.meta)
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                        .padding(.horizontal, Theme.pad)
                        .allowsHitTesting(false)
                }
                .task(id: meta.id) {
                    mood = nil
                    mood = await Moods.top(meta)
                }
                HStack(spacing: 10) {
                    Button {
                        Task {
                            if let m = try? await Cinemeta.shared.meta(meta.type, meta.id) { await playback.play(m) }
                        }
                    } label: {
                        Label(lib.resume(meta.id) != nil ? "Resume" : "Play", systemImage: "play.fill")
                    }
                    .buttonStyle(GlassPill())
                    Button {
                        withAnimation(.snappy) { lib.toggleList(meta) }
                    } label: {
                        Label("My List", systemImage: lib.inList(meta.id) ? "checkmark" : "plus")
                            .contentTransition(.symbolEffect(.replace))
                    }
                    .buttonStyle(GlassPill(primary: false))
                }
                .frame(maxWidth: 420)
                .padding(.horizontal, Theme.pad)
            }
            .padding(.bottom, 14)
        }
        .frame(height: h)
    }
}

/// The magnifying glass at the top right of a screen: opens Search.
struct SearchButton: View {
    var body: some View {
        Button { Router.shared.searching = true } label: { Image(systemName: "magnifyingglass") }
            .accessibilityLabel("Search")
    }
}

/// What a friend said, on Home: who, about what, their stars and words.
/// A score with no words is a narrow card: the poster with who and the stars.
struct ActivityCard: View {
    let said: Said

    private var who: some View {
        HStack(spacing: 5) {
            AsyncImage(url: said.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.25)) }
                .frame(width: 18, height: 18).clipShape(Circle())
            Text(said.name).font(.caption.weight(.semibold)).foregroundStyle(Theme.dim).lineLimit(1)
        }
    }

    /// wide enough for their name, the title and the words (2 lines), measured, within 160...270
    private func textWidth(_ t: String) -> CGFloat {
        func w(_ s: String, _ f: UIFont) -> CGFloat { (s as NSString).size(withAttributes: [.font: f]).width }
        let name = 23 + w(said.name, .systemFont(ofSize: 12, weight: .semibold))
        let title = w(said.title.name, .systemFont(ofSize: 13, weight: .semibold))
        let words = w(t, .systemFont(ofSize: 12)) / 2 + 12
        return min(270, max(160, 68 + max(name, title, words) + 2))
    }

    var body: some View {
        Group {
            if let score = said.score {
                // a game they played: the score to beat
                VStack(alignment: .leading, spacing: 0) {
                    who
                    Spacer(minLength: 0)
                    Text(score.formatted()).font(.system(size: 28, weight: .heavy)).monospacedDigit().foregroundStyle(GameTint.gold)
                        .lineLimit(1).minimumScaleFactor(0.6)
                    HStack(spacing: 6) {
                        Text(said.mode == "endless" ? "Endless best" : "Today's five").font(.caption2.weight(.semibold)).foregroundStyle(Theme.dim).lineLimit(1)
                        Spacer(minLength: 0)
                        Text("Beat it").font(.caption2.weight(.bold)).foregroundStyle(.black)
                            .padding(.horizontal, 8).frame(height: 20)
                            .background(GameTint.gold, in: Capsule())
                    }
                }
                .frame(width: 150, height: 87, alignment: .topLeading)
                .padding(9)
                .background {
                    RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Theme.card)
                    RoundedRectangle(cornerRadius: 16, style: .continuous).fill(LinearGradient(colors: [GameTint.gold.opacity(0.16), .clear], startPoint: .topLeading, endPoint: .bottomTrailing))
                }
            } else if let t = said.text {
                HStack(alignment: .top, spacing: 10) {
                    Art(url: said.title.posterURL).frame(width: 58, height: 87).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                    VStack(alignment: .leading, spacing: 4) {
                        who
                        Text(said.title.name).font(.footnote.weight(.semibold)).lineLimit(1)
                        if let r = said.rating, r > 0 { Stars(score: r, size: 10) }
                        Text(t).font(.caption).foregroundStyle(.white.opacity(0.78)).lineLimit(2).multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    Spacer(minLength: 0)
                }
                // (as wide as the words need: a few words make a narrow card, a long thought a wide one)
                .frame(width: textWidth(t), height: 87, alignment: .topLeading)
                .padding(9)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            } else {
                // a score with no words: the poster, their face on its corner, the stars under it
                VStack(spacing: 6) {
                    Art(url: said.title.posterURL).frame(width: 58, height: 87)
                        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .overlay(alignment: .bottomTrailing) {
                            AsyncImage(url: said.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.25)) }
                                .frame(width: 24, height: 24).clipShape(Circle())
                                .overlay(Circle().stroke(Theme.bg, lineWidth: 2))
                                .offset(x: 5, y: 5)
                        }
                    if let r = said.rating, r > 0 { Stars(score: r, size: 9) }
                }
                // (as tall as the cards with words beside it, so the row keeps one height)
                .frame(width: 70, height: 105, alignment: .top)
            }
        }
        // (laid out to fixed sizes: bigger text would spill out of the row's height)
        .dynamicTypeSize(...DynamicTypeSize.large)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(said.score.map { "\(said.name) scored \($0) on \(said.title.name)" } ?? "\(said.name) on \(said.title.name)")
    }
}

/// An activity card as a button: a title's page, or the game for a score.
struct ActivityLink: View {
    let said: Said
    var body: some View {
        if said.isGame {
            Button { Router.shared.tab = .play; Router.shared.clips.append(Page.game) } label: { ActivityCard(said: said) }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
        } else {
            NavigationLink(value: said.title) { ActivityCard(said: said) }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
                .contextMenu { TitleMenu(meta: said.title) }
        }
    }
}

/// A streaming service to pick, by its logo (its name when there's none).
struct ServiceLogo: View {
    let name: String
    let logo: String?
    let on: Bool

    var body: some View {
        AsyncImage(url: logo.flatMap(URL.init(string:))) { phase in
            if case .success(let img) = phase {
                img.resizable().scaledToFill()
            } else {
                Theme.card.overlay(Text(name).font(.caption2.weight(.bold)).multilineTextAlignment(.center).padding(4))
            }
        }
        .frame(width: 58, height: 58)
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(.white.opacity(on ? 0.95 : 0), lineWidth: 2.5))
        .opacity(on ? 1 : 0.55)
        .scaleEffect(on ? 1 : 0.92)
    }
}

/// How far Home's chips are out, following the scroll.
@MainActor @Observable final class ChipsFold { var reveal: CGFloat = 1 }

/// The chips, folding up under the bar (sliding up, fading, the bar shorter with them) as the page scrolls.
struct FoldingChips<Content: View>: View {
    let fold: ChipsFold
    @ViewBuilder var content: Content
    var body: some View {
        let r = fold.reveal
        content
            .scaleEffect(0.94 + 0.06 * r, anchor: .top)
            .offset(y: -22 * (1 - r))
            .opacity(Double(r * r))
            .frame(height: 56 * r, alignment: .top)
            .clipped()
            .allowsHitTesting(r > 0.6)
    }
}
