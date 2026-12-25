// A title's page, Apple TV style: the artwork (a scene clip with Pro)
// stretches under the top, then the logo, Play, My List and Trailer, the
// story, episodes by season, cast, and More Like This.

import SwiftUI
import TipKit

struct DetailView: View {
    let preview: MetaPreview
    @State private var meta: MetaDetail?
    @State private var failed = false
    @State private var season = 1
    @State private var similar: [MetaPreview] = []
    @State private var showStreams: StreamTarget?
    /// holding Download: choose the version
    @State private var pickDownload: StreamTarget?
    @State private var picked: (StreamTarget, Stream)?
    @State private var sharing = false
    @State private var held = false   // a long press on Play opened the list: the lift-off isn't a tap
    @State private var trailer: String?
    @State private var moreText = false
    @State private var lib = Library.shared
    @State private var playback = Playback.shared
    @State private var scrolled = false
    /// scrolling down the page: back and share step out of the way (back up: they're there again)
    @State private var hideTop = false
    /// "Saved to My List" at the foot, with a way into your other lists
    @State private var savedBar = false
    @State private var savedStamp = Date.distantPast
    @State private var choosing = false
    /// the one-liner and the mood, from the couch server
    struct Extras: Decodable {
        struct Collection: Decodable { let name: String; let items: [MetaPreview] }
        let tagline: String?
        /// how old you should be ("16+")
        var age: String?
        /// why it's rated so ("violence", "language"), when the rating says
        var reasons: [String]?
        /// its wide artwork with no title painted on it
        var backdrop: String?
        /// its art standing up, with no words on it (a textless poster), for a full phone screen
        var tall: String?
        /// the one service it belongs to
        struct Service: Decodable { let name: String; let logo: String?; var wordmark: String? }
        var service: Service?
        let mood: [String]?
        /// a scene "during" the credits, "after" them, or "both"
        var stay: String?
        let collection: Collection?
    }
    enum Section: String { case episodes = "Episodes", collection = "Collection", more = "More Like This", book = "Book" }
    @State private var section: Section?
    @State private var lit: String?
    @State private var extras: Extras?
    /// the novel it comes from
    @State private var book: BookInfo?
    /// friends left moments in it for you
    @State private var waiting: Moments.Waiting?
    @State private var bookAlone = false
    /// "Based on" was tapped: down to the book
    @State private var toBook = 0
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.dismiss) private var dismiss
    @Environment(TitleCard.self) private var card: TitleCard?
    @State private var me = UUID()
    /// the page is at its very top (so a pull down means "back", not "scroll")
    @State private var atTop = true
    /// opened straight from a screen that has no navigation bar (Home, Clips): this page has none either, and draws its own
    /// back and share. (A bar that comes and goes between two pages shoves the one underneath down and back as you return.)
    @State private var barless = true

    /// Back: the card comes off (or, on a page pushed some other way, a plain back).
    private func leave() {
        if let card { card.close() } else { dismiss() }
    }

    var body: some View {
        ScrollViewReader { proxy in
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                header
                if let m = meta {
                    content(m).padding(.top, 0)
                } else if failed {
                    ContentUnavailableView("couldn't load this title", systemImage: "wifi.slash").padding(.top, 40)
                } else {
                    // (only if it's slow: a quick load never flashes a spinner)
                    CouchLoader().frame(maxWidth: .infinity).padding(.top, 40).appearsAfter(0.8)
                }
            }
            .padding(.bottom, 40)
            // pulled down at the top: the card itself comes off under the thumb (the page doesn't bounce)
            .background { if let card { PullDown(card: card) } }
        }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y > 380 } action: { _, v in scrolled = v }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y <= 2 } action: { _, v in atTop = v; card?.atTop = v }
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y } action: { old, new in
            let d = new - old
            let hide = new < 80 ? false : d > 4 ? true : d < -4 ? false : hideTop
            if hide != hideTop { withAnimation(.easeOut(duration: 0.22)) { hideTop = hide } }
        }
        // back from the player: to the episode (once the page has loaded)
        .task(id: focusKey) { await focusIfAsked(proxy) }
        .onChange(of: toBook) {
            bookAlone = true
            withAnimation(.snappy(duration: 0.45)) {
                section = .book
                proxy.scrollTo("sections", anchor: .top)
            }
        }
        }
        .background(Theme.bg)
        .ignoresSafeArea(edges: .top)
        .overlay(alignment: .top) {
            if barless {
                GeometryReader { g in
                    HStack {
                        Spacer()
                        // close, top right (share is with Save and Watched now)
                        Button { leave() } label: {
                            Image(systemName: "xmark").font(.system(size: 15, weight: .bold))
                                .frame(width: 38, height: 38).glass(Circle()).contentShape(Circle())
                        }
                        .accessibilityLabel("Close")
                    }
                    .foregroundStyle(.white)
                    .padding(.horizontal, 16)
                    // (right at the top, just under the battery: the screen's own top inset less a little)
                    .padding(.top, max(8, Screen.top - 12))
                    .opacity(hideTop ? 0 : 1)
                    .offset(y: hideTop ? -70 : 0)
                    .allowsHitTesting(!hideTop)
                }
                .frame(height: 0, alignment: .top)
            }
        }
        .toolbar(barless || hideTop ? .hidden : .visible, for: .navigationBar)
        // (no name up here: the logo on the page says it)
        .navigationTitle("")
        // Handoff: this title is what you're on (your iPad picks it up in couch; a Mac opens its page)
        .userActivity("com.midnite.couch.title") { a in
            a.title = preview.name
            a.userInfo = ["id": preview.id, "type": preview.type.rawValue]
            a.isEligibleForHandoff = true
            a.webpageURL = URL(string: "\(crewURL)/t/\(preview.type.rawValue)/\(preview.id)")
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(scrolled ? .visible : .hidden, for: .navigationBar)
        .navigationBarBackButtonHidden(true)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { leave() } label: { Image(systemName: "xmark").font(.system(size: 15, weight: .bold)) }
                    .accessibilityLabel("Close")
            }
        }
        .task(id: preview.id) { await load() }
        .overlay(alignment: .bottom) {
            if savedBar {
                HStack(spacing: 12) {
                    Art(url: base.posterURL).frame(width: 34, height: 51).clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
                    Text("Saved to My List").font(.subheadline.weight(.semibold))
                    Spacer(minLength: 8)
                    Button("Add to a list") { savedBar = false; choosing = true }
                        .font(.subheadline.weight(.semibold)).foregroundStyle(Color(uiColor: .systemBlue))
                }
                .padding(.horizontal, 14).padding(.vertical, 10)
                .glass(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .padding(.horizontal, 14)
                .padding(.bottom, 8)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .task(id: savedStamp) {
                    try? await Task.sleep(for: .seconds(3.2))
                    withAnimation(.easeIn(duration: 0.2)) { savedBar = false }
                }
            }
        }
        .sheet(isPresented: $choosing) { SaveSheet(meta: base) }
        // a stream picked from the list plays once the sheet has gone (playing over it crashed)
        .sheet(item: $showStreams, onDismiss: {
            if let (t, st) = picked {
                picked = nil
                Task { await playback.play(t.meta, episode: t.episode, stream: st) }
            }
        }) { t in StreamPicker(target: t) { st in picked = (t, st) } }
        .sheet(item: $pickDownload) { t in
            StreamPicker(target: t) { st in Task { await Downloads.shared.start(t.meta, episode: t.episode, stream: st) } }
        }
        .sheet(item: Binding(get: { trailer.map { YT(id: $0) } }, set: { trailer = $0?.id })) { t in
            TrailerSheet(id: t.id)
        }
    }

    private var base: MetaPreview { meta?.preview ?? preview }

    // MARK: header

    private var header: some View {
        let h: CGFloat = size == .regular ? 560 : 470
        let under: CGFloat = 190
        return GeometryReader { g in
            let y = g.frame(in: .scrollView).minY
            let pull = max(0, y)
            // (going up the page, the artwork lags behind: it's further away)
            let drift = min(140, max(0, -y) * 0.38)
            // (it runs on under the facts and Play, blurring as it goes)
            // (an overlay on a fixed box: a wide picture is cut evenly from both sides, its middle in view)
            Color.clear
                .frame(width: g.size.width, height: h + under + pull)
                .overlay(alignment: .center) { ClipBackdrop(meta: base, active: !scrolled) }
                .clipped()
                .footBlur(0.52)
                .overlay(Grain())
                .offset(y: -pull + drift)
        }
        .frame(height: h)
        .overlay(alignment: .bottom) {
            VStack(spacing: 10) {
                // (whose it is, over its name: a service's own series or film)
                ServiceBadge(meta: base, words: true, side: 20)
                TitleLogo(meta: base, maxHeight: size == .regular ? 130 : 96, maxWidth: size == .regular ? 400 : 280)
            }
            .padding(.bottom, 12)
        }
    }

    // MARK: body

    /// "Alia left 3 moments in here for you"
    private func momentsWaiting(_ w: Moments.Waiting) -> some View {
        HStack(spacing: 10) {
            HStack(spacing: -8) { ForEach(w.faces) { SmallFace(name: $0.name, avatar: $0.avatar, side: 26) } }
            Text(w.words).font(.footnote.weight(.medium)).foregroundStyle(.white.opacity(0.85))
        }
        .transition(.opacity)
        .accessibilityElement(children: .combine)
    }

    /// there's something after the credits: worth knowing before you get up
    private func stayLine(_ stay: String) -> some View {
        let when = stay == "during" ? "during the credits" : stay == "both" ? "during the credits, and one after" : "after the credits"
        return HStack(spacing: 10) {
            Image(systemName: "popcorn.fill").font(.system(size: 14)).foregroundStyle(Theme.dim).frame(width: 26)
            Text("Stay: there's a scene \(when)").font(.footnote.weight(.medium)).foregroundStyle(.white.opacity(0.85))
        }
        .transition(.opacity)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func content(_ m: MetaDetail) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            facts(m).frame(maxWidth: .infinity)
            actions(m)
            if let t = extras?.tagline, !t.isEmpty {
                // the poster's one-liner, set like a line on the poster
                Text("\u{201C}\(t)\u{201D}")
                    .font(.system(.body, design: .serif).italic())
                    .lineSpacing(1)
                    .foregroundStyle(.white.opacity(0.92))
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, 8)
                    .transition(.opacity.combined(with: .offset(y: 6)))
            }
            if let d = m.description, !d.isEmpty {
                Text(d)
                    .font(.subheadline)
                    .lineSpacing(2)
                    .foregroundStyle(.white.opacity(0.85))
                    .lineLimit(moreText ? nil : 4)
                    .onTapGesture { withAnimation(.snappy) { moreText.toggle() } }
            }
            if let r = Recap(m) { r }
            people(m)
            if let w = waiting { momentsWaiting(w) }
            if let stay = extras?.stay { stayLine(stay) }
            if let mood = extras?.mood, !mood.isEmpty { MoodCloud(words: mood) }
        }
        .animation(.easeOut(duration: 0.35), value: extras?.tagline)
        .padding(.horizontal, Theme.pad)
        .frame(maxWidth: 760)
        .frame(maxWidth: .infinity)

        ReviewsSection(meta: m.preview)
            .padding(.horizontal, Theme.pad)
            .padding(.top, 26)
            .frame(maxWidth: 760)
            .frame(maxWidth: .infinity)

        // the trailer, right there: its picture with a play button; a tap plays it in place
        if let yt = m.trailerStreams?.compactMap(\.ytId).first {
            TrailerEmbed(id: yt)
                .id(yt)
                .padding(.horizontal, Theme.pad)
                .padding(.top, 28)
                .frame(maxWidth: 760)
                .frame(maxWidth: .infinity)
        }

        // Episodes · Collection · More Like This: one at a time, picked along the top
        let col = extras?.collection?.items.filter { $0.id != m.id } ?? []
        let tabs = sections(m, col)
        if !tabs.isEmpty {
            let on = section.flatMap { tabs.contains($0) ? $0 : nil } ?? tabs.first { $0 != .book } ?? tabs[0]
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 24) {
                    ForEach(tabs, id: \.self) { t in
                        Button { withAnimation(.snappy(duration: 0.25)) { section = t } } label: {
                            Text(t == .book ? (book?.label ?? t.rawValue) : t.rawValue)
                                .font(.headline)
                                .foregroundStyle(t == on ? .white : Theme.faint)
                                .padding(.top, 10)
                                .overlay(alignment: .top) { if t == on { Capsule().fill(.white).frame(height: 3) } }
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(t == on ? .isSelected : [])
                    }
                }
                .padding(.horizontal, Theme.pad)
            }
            .padding(.top, 28)
            .id("sections")
            .sensoryFeedback(.selection, trigger: section)

            switch on {
            case .episodes:
                EpisodesSection(meta: m, season: $season, pickStream: { e in
                    showStreams = StreamTarget(meta: m, episode: e)
                }, lit: lit, chooseDownload: { e in
                    pickDownload = StreamTarget(meta: m, episode: e)
                })
                .padding(.top, 16)
            case .book:
                if let book { BookSection(info: book).padding(.top, 16) }
            case .collection:
                grid(col).padding(.top, 16)
            case .more:
                grid(similar).padding(.top, 16)
            }
        }
    }

    /// what there is to pick from (the book last, and never the one that's open by itself)
    private func sections(_ m: MetaDetail, _ col: [MetaPreview]) -> [Section] {
        var s: [Section] = []
        if m.type == .series, !m.seasons.isEmpty { s.append(.episodes) }
        if !col.isEmpty { s.append(.collection) }
        if !similar.isEmpty { s.append(.more) }
        // (alone only once everything else has had its time to come)
        if book != nil, !s.isEmpty || bookAlone { s.append(.book) }
        return s
    }

    private func grid(_ items: [MetaPreview]) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)], spacing: 12) {
            ForEach(items) { x in
                TitleLink(x) {
                    Art(url: x.posterURL)
                        .aspectRatio(2 / 3, contentMode: .fill)
                        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                }
                .buttonStyle(PressScale())
                .contextMenu { TitleMenu(meta: x) }
                .accessibilityLabel(x.name)
            }
        }
        .padding(.horizontal, Theme.pad)
    }

    private func facts(_ m: MetaDetail) -> some View {
        VStack(spacing: 6) {
            HStack(spacing: 8) {
                if let y = m.releaseInfo ?? m.year { Text(y) }
                if let a = extras?.age { dot; Text(a).padding(.horizontal, 5).padding(.vertical, 1).overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(Theme.dim, lineWidth: 1)) }
                if let r = m.runtime, !r.isEmpty { dot; Text(r) }
                if let r = m.imdbRating, !r.isEmpty { dot; Label(r, systemImage: "star.fill").labelStyle(.titleAndIcon) }
                if m.type == .series, m.seasons.filter({ $0 > 0 }).count > 0 { dot; Text("\(m.seasons.filter { $0 > 0 }.count) Season\(m.seasons.filter { $0 > 0 }.count == 1 ? "" : "s")") }
            }
            .font(.meta)
            .foregroundStyle(Theme.dim)
            if let g = m.genres, !g.isEmpty {
                Text(g.prefix(4).joined(separator: " · ")).font(.meta).foregroundStyle(Theme.faint)
            }
        }
    }
    private var dot: some View { Text("·").foregroundStyle(Theme.faint) }

    private func actions(_ m: MetaDetail) -> some View {
        let next = m.type == .series ? playback.upNext(m) : nil
        let resume = lib.resume(m.id)
        let resuming = resume.map { !$0.finished && $0.videoId == (next?.id ?? m.id) } ?? false
        return VStack(spacing: 10) {
            if let mo = Router.shared.moment, mo.id == m.id {
                // someone shared a moment from this
                let ep = m.videos?.first { $0.id == mo.videoId }
                Button {
                    Router.shared.moment = nil
                    Task { await playback.play(m, episode: ep, from: mo.at) }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "scissors")
                        Text("Play the shared moment")
                        Text([ep?.code, mo.clock].compactMap { $0 }.joined(separator: " · ")).foregroundStyle(.white.opacity(0.6))
                    }
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: .infinity).frame(height: 44)
                    .glass(Capsule())
                }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
            }
            // tap plays the best one; hold to choose how to watch (quality, language)
            Button {
                if held { held = false; return }
                Task { await playback.play(m, episode: next) }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "play.fill")
                    Text(resuming ? "Resume" : "Play")
                    if let next { Text(next.code).foregroundStyle(.black.opacity(0.55)) }
                }
            }
            .buttonStyle(PillButton())
            .simultaneousGesture(LongPressGesture(minimumDuration: 0.45).onEnded { _ in
                held = true
                showStreams = StreamTarget(meta: m, episode: next)
                Task { try? await Task.sleep(for: .seconds(1)); held = false }
            })
            .sensoryFeedback(.impact(weight: .medium), trigger: showStreams != nil)
            .accessibilityAction(named: "Choose how to watch") { showStreams = StreamTarget(meta: m, episode: next) }
            .popoverTip(HoldPlayTip(), arrowEdge: .bottom)
            if resuming, let r = resume {
                HStack(spacing: 10) {
                    ProgressBar(value: r.fraction).frame(height: 3).clipShape(Capsule())
                    Text(r.left).font(.caption).foregroundStyle(Theme.dim)
                }
            }
            HStack(spacing: 0) {
                // save, like Instagram: a tap puts it on My List (and offers your
                // other lists); a long press goes straight to choosing lists
                StackedAction(symbol: lib.inList(m.id) ? "bookmark.fill" : "bookmark", title: lib.inList(m.id) ? "Saved" : "Save")
                    .onTapGesture {
                        let was = lib.inList(m.id)
                        withAnimation(.snappy) { lib.toggleList(m.preview) }
                        withAnimation(.easeOut(duration: 0.2)) { savedBar = !was }
                        if !was { savedStamp = .now }
                    }
                    .onLongPressGesture(minimumDuration: 0.35) { savedBar = false; choosing = true }
                    .sensoryFeedback(.impact(weight: .light), trigger: lib.inList(m.id))
                    .sensoryFeedback(.selection, trigger: choosing)
                    .accessibilityAddTraits(.isButton)
                    .accessibilityAction(named: "Choose lists") { choosing = true }
                if m.type == .movie || !m.seasons.isEmpty {
                    let seen = m.type == .movie ? lib.isWatched(m.id) : lib.seriesWatched(m)
                    Button {
                        withAnimation(.snappy) {
                            if m.type == .movie { lib.setWatched(m.preview, !seen) } else { lib.setSeriesWatched(m, !seen) }
                        }
                        HUD.show(seen ? "eye.slash" : "eye.fill", seen ? "Not watched" : (m.type == .movie ? "Marked \(m.name) watched" : "Marked every episode watched"))
                    } label: {
                        // (it blinks as it changes)
                        StackedAction(symbol: seen ? "eye.fill" : "eye", title: "Watched")
                            .keyframeAnimator(initialValue: 1.0, trigger: seen) { v, y in v.scaleEffect(x: 1, y: y, anchor: .top) } keyframes: { _ in
                                CubicKeyframe(0.08, duration: 0.09)
                                CubicKeyframe(1.0, duration: 0.13)
                            }
                    }
                    .sensoryFeedback(.success, trigger: seen)
                }
                // download it to watch with no internet (a series: the next episode); hold to choose the version
                if m.type == .movie || next != nil {
                    DownloadButton(meta: m, episode: next) { pickDownload = StreamTarget(meta: m, episode: next) }
                }
                // Share and Party in one: a small sheet with both (like Play's long press)
                Button { sharing = true } label: {
                    VStack(spacing: 5) {
                        Image(systemName: "square.and.arrow.up")
                            .font(.system(size: 20, weight: .medium))
                            .frame(height: 24)
                            .overlay(alignment: .bottomTrailing) {
                                if Account.shared.crew {
                                    Image(systemName: "party.popper.fill").font(.system(size: 9, weight: .bold))
                                        .padding(2.5).background(Circle().fill(Color.black)).offset(x: 9, y: 3)
                                }
                            }
                        Text("Share").font(.caption2.weight(.medium)).foregroundStyle(.white.opacity(0.88)).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity).frame(height: 52).contentShape(Rectangle())
                }
                .sheet(isPresented: $sharing) { ShareOrParty(meta: m.preview, link: URL(string: "\(crewURL)/t/\(m.type.rawValue)/\(m.id)")!) }
            }
            .buttonStyle(PressScale())
            .foregroundStyle(.white)
        }
    }

    @ViewBuilder
    private func people(_ m: MetaDetail) -> some View {
        // tap a name for their page (what else they're in)
        VStack(alignment: .leading, spacing: 6) {
            if let c = m.cast, !c.isEmpty { names("Cast", Array(c.prefix(6))) }
            if let d = m.director, !d.isEmpty { names("Creator", d) }
            if let book {
                Button { toBook += 1 } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text("Based on").foregroundStyle(Theme.dim)
                        Text(book.line).foregroundStyle(Theme.dim).multilineTextAlignment(.leading)
                    }
                    .font(.footnote)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .transition(.opacity)
            }
        }
    }

    private func names(_ label: String, _ list: [String]) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(label).foregroundStyle(Theme.dim)
            Flow(spacing: 0, centered: false) {
                ForEach(Array(list.enumerated()), id: \.offset) { i, n in
                    NavigationLink(value: Page.person(n)) {
                        Text(n + (i < list.count - 1 ? ", " : "")).foregroundStyle(Theme.dim)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .font(.footnote)
    }

    // MARK: data

    private var focusKey: String {
        let at: Double = Router.shared.episodeFocus?.at.timeIntervalSince1970 ?? 0
        return "\(at)|\(meta != nil)"
    }
    private func focusIfAsked(_ proxy: ScrollViewProxy) async {
        guard meta != nil, let f = Router.shared.episodeFocus, f.title == preview.id else { return }
        await bring(f, proxy)
    }

    /// back from the player: its season, the Episodes tab, scrolled to the episode, ringed for a moment
    private func bring(_ f: Router.EpisodeFocus, _ proxy: ScrollViewProxy) async {
        Router.shared.episodeFocus = nil
        guard let m = meta, m.type == .series else { return }
        if m.seasons.contains(f.season) { season = f.season }
        section = .episodes
        try? await Task.sleep(for: .seconds(0.45))
        withAnimation(.snappy(duration: 0.5)) { proxy.scrollTo("ep:\(f.episode)", anchor: .center) }
        try? await Task.sleep(for: .seconds(0.4))
        lit = f.episode
        try? await Task.sleep(for: .seconds(2.2))
        if lit == f.episode { lit = nil }
    }

    private func load() async {
        failed = false
        let began = Date()
        do {
            let m = try await Cinemeta.shared.meta(preview.type, preview.id)
            // (the page is still zooming in for a third of a second: the rest of it arrives once it has, and fades in)
            let early = 0.36 - Date().timeIntervalSince(began)
            if meta == nil, early > 0 { try? await Task.sleep(for: .seconds(early)) }
            withAnimation(.easeOut(duration: 0.22)) { meta = m }
            if m.type == .series {
                season = playback.upNext(m)?.season ?? m.seasons.first ?? 1
                // (asked to open on an episode: that season, its episodes showing)
                if let f = Router.shared.focus, f.0 == m.id {
                    Router.shared.focus = nil
                    if m.seasons.contains(f.1) { season = f.1 }
                    section = .episodes
                }
            }
            if m.id.hasPrefix("tt"), let u = URL(string: "\(crewURL)/extras?id=\(m.id)&type=\(m.type.rawValue)") {
                Task { extras = await TitleExtras.shared.get(m.preview); _ = u }
            }
            Task {
                let w = await Moments.waiting(m.id)
                withAnimation(.easeOut(duration: 0.3)) { waiting = w }
            }
            Task {
                let b = await Books.shared.get(m.id)
                withAnimation(.easeOut(duration: 0.3)) { book = b }
                try? await Task.sleep(for: .seconds(4))
                withAnimation(.easeOut(duration: 0.3)) { bookAlone = true }
                // (the simulator's picture of it)
                if b != nil, ProcessInfo.processInfo.arguments.contains("-book") {
                    try? await Task.sleep(for: .seconds(3))
                    toBook += 1
                }
            }
            similar = Sources.shared.openEnded ? await Cinemeta.shared.similar(m) : []
        } catch {
            failed = true
        }
    }
}

/// A title's mood: its keywords as a loose cloud of glass chips, the first
/// ones larger, drifting in one after another.
struct MoodCloud: View {
    let words: [String]
    @State private var shown = false

    var body: some View {
        VStack(spacing: 10) {
            Flow(spacing: 7, maxLines: 3) {
                ForEach(Array(words.prefix(10).enumerated()), id: \.offset) { i, w in
                    Text(w)
                        .font(i < 2 ? .subheadline.weight(.semibold) : i < 5 ? .footnote.weight(.medium) : .caption)
                        .foregroundStyle(.white.opacity(i < 2 ? 0.95 : i < 5 ? 0.8 : 0.62))
                        .padding(.horizontal, i < 2 ? 13 : 10).padding(.vertical, i < 2 ? 7 : 5)
                        .glass(Capsule())
                        .opacity(shown ? 1 : 0)
                        .scaleEffect(shown ? 1 : 0.85)
                        .animation(.spring(duration: 0.45, bounce: 0.3).delay(Double(i) * 0.05), value: shown)
                }
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 6)
        .onAppear { shown = true }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("The mood: " + words.prefix(10).joined(separator: ", "))
    }
}

/// Choosing lists for a title, the way Instagram's "save to collection"
/// does: My List first (it holds everything), then your own, then a new one.
struct SaveSheet: View {
    let meta: MetaPreview
    @State private var lib = Library.shared
    @State private var naming = false
    @State private var name = ""
    @Environment(\.dismiss) private var dismiss

    private func line(_ title: String, _ items: [MetaPreview], on: Bool, tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            HStack(spacing: 12) {
                Art(url: items.first?.posterURL).frame(width: 40, height: 40).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).font(.subheadline.weight(.semibold)).lineLimit(1)
                    Text("\(items.count) title\(items.count == 1 ? "" : "s")").font(.caption).foregroundStyle(Theme.dim)
                }
                Spacer()
                Image(systemName: on ? "bookmark.fill" : "bookmark").font(.system(size: 19, weight: .medium))
                    .contentTransition(.symbolEffect(.replace))
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("Save to").font(.headline)
                Spacer()
                Button { naming = true } label: { Label("New list", systemImage: "plus").font(.subheadline.weight(.semibold)) }
            }
            ScrollView {
                VStack(spacing: 14) {
                    line("My List", lib.myList, on: lib.inList(meta.id)) { withAnimation(.snappy) { lib.toggleList(meta) } }
                    ForEach(lib.lists) { l in
                        line(l.name, l.items, on: lib.isIn(l, meta.id)) { withAnimation(.snappy) { lib.toggle(meta, in: l) } }
                    }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .padding(20)
        .presentationDetents([.height(min(520, CGFloat(150 + 54 * (lib.lists.count + 1))))])
        .presentationDragIndicator(.visible)
        .presentationBackground(.regularMaterial)
        .preferredColorScheme(.dark)
        .sensoryFeedback(.selection, trigger: lib.myList.count + lib.lists.reduce(0) { $0 + $1.items.count })
        .alert("New list", isPresented: $naming) {
            TextField("Halloween, with dad…", text: $name)
            Button("Create") { _ = lib.newList(name, with: meta); name = "" }
            Button("Cancel", role: .cancel) { name = "" }
        }
    }
}

struct YT: Identifiable { let id: String }

/// What the stream picker is for: a movie, or one episode.
struct StreamTarget: Identifiable {
    let meta: MetaDetail
    let episode: Episode?
    var id: String { episode?.id ?? meta.id }
}


/// Share's sheet: send the title to someone, or start a watch party for it.
struct ShareOrParty: View {
    let meta: MetaPreview
    let link: URL
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(meta.name).font(.headline).lineLimit(1).padding(.bottom, 4)
            ShareLink(item: link) { row("square.and.arrow.up", "Share", "Send a link to it") }
            if Account.shared.crew {
                Button {
                    dismiss()
                    Task { try? await Task.sleep(for: .milliseconds(350)); Router.shared.party = meta }
                } label: { row("party.popper", "Watch party", "Watch it together, in sync") }
            }
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .padding(20)
        .frame(maxWidth: .infinity, alignment: .leading)
        .presentationDetents([.height(Account.shared.crew ? 230 : 160)])
        .presentationDragIndicator(.visible)
        .presentationBackground(.ultraThinMaterial)
    }

    private func row(_ symbol: String, _ title: String, _ sub: String) -> some View {
        HStack(spacing: 14) {
            Image(systemName: symbol).font(.system(size: 19, weight: .medium)).frame(width: 40, height: 40)
                .background(Color.white.opacity(0.1), in: Circle())
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.body.weight(.semibold))
                Text(sub).font(.footnote).foregroundStyle(.white.opacity(0.6))
            }
            Spacer()
        }
        .padding(12)
        .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .contentShape(Rectangle())
    }
}


/// The page's scroll view, watched from the inside: pulling down while it's at the top (or carrying on
/// down once it gets there) takes the card off the screen under the thumb, in any direction, instead of
/// scrolling; it doesn't bounce at the top. Let go past ~110pt, or with a flick down, and it closes.
private struct PullDown: UIViewRepresentable {
    let card: TitleCard
    func makeCoordinator() -> Hook { Hook(card: card) }
    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        v.isUserInteractionEnabled = false
        context.coordinator.probe = v
        DispatchQueue.main.async { context.coordinator.attach() }
        return v
    }
    func updateUIView(_ v: UIView, context: Context) {
        context.coordinator.card = card
        if context.coordinator.scroll == nil { DispatchQueue.main.async { context.coordinator.attach() } }
    }

    @MainActor final class Hook: NSObject {
        var card: TitleCard
        weak var probe: UIView?
        weak var scroll: UIScrollView?
        private var engaged = false
        private var from: CGPoint = .zero
        init(card: TitleCard) { self.card = card }

        func attach() {
            guard scroll == nil else { return }
            var v = probe?.superview
            while let cur = v, !(cur is UIScrollView) { v = cur.superview }
            guard let sv = v as? UIScrollView else { return }
            scroll = sv
            sv.bounces = false
            sv.panGestureRecognizer.addTarget(self, action: #selector(pan(_:)))
        }

        private var top: CGFloat { -(scroll?.adjustedContentInset.top ?? 0) }

        @objc func pan(_ g: UIPanGestureRecognizer) {
            guard let sv = scroll, !card.leaving else { return }
            let t = g.translation(in: sv.window)
            switch g.state {
            case .began:
                engaged = false
            case .changed:
                let atTop = sv.contentOffset.y <= top + 0.5
                if !engaged, atTop, g.velocity(in: sv.window).y > 0 {
                    // (from here on the finger has the card; what it moved before was the page)
                    engaged = true
                    from = t
                }
                guard engaged else { return }
                sv.contentOffset.y = top
                card.drag = CGSize(width: t.x - from.x, height: max(-40, t.y - from.y))
            case .ended, .cancelled, .failed:
                guard engaged else { return }
                engaged = false
                let v = g.velocity(in: sv.window)
                if g.state == .ended, card.drag.height > 110 || v.y > 700 || hypot(card.drag.width, card.drag.height) > 170 {
                    card.close()
                } else {
                    withAnimation(.spring(duration: 0.4, bounce: 0.18)) { card.drag = .zero }
                }
            default: break
            }
        }
    }
}
