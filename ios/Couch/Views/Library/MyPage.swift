// Your own page: who you are on the couch, your year in numbers, your
// friends, your month and your wrapped, and the lists you've made.

import SwiftUI

struct MyPage: View {
    @State private var account = Account.shared
    @State private var friends = Friends.shared
    @State private var lib = Library.shared
    @State private var history = History.shared
    @State private var clipbook = Clipbook.shared
    @State private var naming = false
    @State private var wrapped = false
    /// (last time's, from the first frame: the page doesn't drop down when it arrives)
    @State private var banner: URL? = UserDefaults.standard.url(forKey: "me.banner")
    /// Wrapped is for the end of the year: December (and the first week after), once there's a year to tell
    private var wrappedOut: Bool {
        let c = Calendar.current.dateComponents([.month, .day], from: .now)
        return c.month == 12 && history.year(year).count >= 5
    }

    private var year: Int { Calendar.current.component(.year, from: .now) }
    private var name: String { account.discord?.name ?? account.couch?.name ?? (friends.name.isEmpty ? "You" : friends.name) }

    /// My List is on your page for others (kept on the phone so the switch doesn't wait on the network)
    @AppStorage("profile.listOpen") private var listOpen = false
    /// my own page as others see it (for what I've earned)
    @State private var mine: MemberPage?

    /// my picture (with the crown, for the endless champion)
    private var face: some View {
        AsyncImage(url: account.discord?.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: {
            Circle().fill(LinearGradient(colors: [GameTint.violet.opacity(0.7), GameTint.gold.opacity(0.6)], startPoint: .topLeading, endPoint: .bottomTrailing))
                .overlay(Text(String(name.prefix(1)).uppercased()).font(.title.weight(.heavy)))
        }
        .frame(width: 76, height: 76).clipShape(Circle())
        .overlay(Circle().stroke(mine?.crowned == true ? GameTint.gold : .clear, lineWidth: 3))
        // (the endless champion wears the crown)
        .overlay(alignment: .top) {
            if mine?.crowned == true {
                Image(systemName: "crown.fill").font(.system(size: 22)).foregroundStyle(GameTint.gold)
                    .shadow(color: .black.opacity(0.5), radius: 3).offset(y: -17)
                    .accessibilityLabel("Endless champion")
            }
        }
    }

    @ViewBuilder private var earned: some View {
        // what you've earned
        if let b = mine?.badges, !b.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(b) { x in
                        Label(x.label, systemImage: x.symbol).font(.caption.weight(.bold))
                            .padding(.horizontal, 10).frame(height: 28)
                            .foregroundStyle(x.tint)
                            .background(x.tint.opacity(0.14), in: Capsule())
                    }
                }
            }
            .scrollClipDisabled()
            .padding(.top, -8)
        }

    }

    /// where to go from here
    private var links: some View {
        VStack(spacing: 10) {
            NavigationLink(value: Page.myLists) {
                row("My Lists", "bookmark.fill", badge: lib.myList.isEmpty ? nil : "\(lib.myList.count)")
            }
            .buttonStyle(PressScale())
            Button { if account.pro { Router.shared.me.append(Page.month) } else { Router.shared.paywall = true } } label: { row("Your month", "calendar", locked: !account.pro) }
                .buttonStyle(PressScale())
            if wrappedOut {
                Button { if account.pro { wrapped = true } else { Router.shared.paywall = true } } label: {
                    row("Your \(String(year)) wrapped", "sparkles", locked: !account.pro, glow: true)
                }
                .buttonStyle(PressScale())
            }
        }
    }

    /// my name, my couch name, Pro
    private var who: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(name).font(.title2.weight(.heavy)).lineLimit(1)
            if account.isPerson {
                Button { naming = true } label: {
                    Label(friends.handle.map { "@\($0)" } ?? "Pick your couch name", systemImage: friends.handle == nil ? "at" : "pencil")
                        .font(.subheadline).foregroundStyle(Theme.dim)
                }
            } else {
                Button { Router.shared.settings = true } label: {
                    Label("Sign in to add friends and share lists", systemImage: "person.crop.circle.badge.plus").font(.subheadline)
                }
            }
            if account.pro { Label("couch Pro", systemImage: "checkmark.seal.fill").font(.caption.weight(.bold)).foregroundStyle(GameTint.gold) }
        }
    }

    /// what you watched last
    @ViewBuilder private var recentRow: some View {
        let lately: [WatchedTitle] = history.recent(14)
        if !lately.isEmpty {
            VStack(alignment: .leading, spacing: 10) {
                Text("Recently Watched").font(.rowTitle)
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(spacing: 8) {
                        ForEach(lately) { (w: WatchedTitle) in RecentCard(watched: w) }
                    }
                    .scrollTargetLayout()
                }
                .scrollTargetBehavior(.viewAligned)
                .scrollClipDisabled()
            }
        }
    }

    /// your saved clips (a view of its own: inline, Xcode 27 gives up type-checking the page)
    private var clipsRow: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Your clips").font(.rowTitle)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 10) {
                    ForEach(clipbook.clips) { (c: SavedClip) in
                        clipCard(c)
                    }
                }
            }
            .scrollClipDisabled()
        }
    }

    private func clipCard(_ c: SavedClip) -> some View {
        Button { clipbook.play(c) } label: { ClipCard(clip: c) }
            .buttonStyle(PressScale())
            .foregroundStyle(.white)
            .contextMenu { clipMenu(c) }
    }

    /// (its own function: inline, Xcode 27 gives up type-checking the row)
    @ViewBuilder private func clipMenu(_ c: SavedClip) -> some View {
        if let l = c.link {
            ShareLink(item: l) { Label("Share", systemImage: "square.and.arrow.up") }
        }
        Button { Router.shared.present(c.meta, from: nil) } label: { Label("Go to title", systemImage: "info.circle") }
        Button(role: .destructive) {
            withAnimation(.snappy) { clipbook.remove(c) }
        } label: { Label("Delete clip", systemImage: "trash") }
    }

    /// roughly how long a watched title took (a film ~110 min, an episode ~45)
    private static func minutes(_ w: WatchedTitle) -> Int {
        if w.type == .movie { return w.minutes ?? 110 }
        let eps: Int = max(1, w.episodes ?? 1)
        let each: Int = w.minutes ?? 45
        return eps * each
    }

    /// the year so far
    private var yearTiles: some View {
        let watched: [WatchedTitle] = history.year(year)
        let mins: Int = watched.reduce(0) { (n: Int, w: WatchedTitle) -> Int in n + Self.minutes(w) }
        let seen: String = String(watched.count)
        let seenWord: String = "titles in " + String(year)
        let hours: String = "~" + String(Int((Double(mins) / 60).rounded()))
        let listed: String = String(lib.myList.count)
        let pals: String = String(friends.friends.count)
        let palsWord: String = friends.friends.count == 1 ? "friend" : "friends"
        return HStack(spacing: 10) {
            tile(seen, seenWord, GameTint.gold)
            tile(hours, "hours", GameTint.flame)
            tile(listed, "on My List", GameTint.green)
            // (friends themselves are on My couch: this takes you to them)
            NavigationLink(value: Page.friends) { tile(pals, palsWord, GameTint.violet) }.buttonStyle(PressScale())
        }
    }

    /// your banner (the one your page shows everyone), from the very top of the screen; pulled down, more of it shows
    private func bannerView(_ banner: URL) -> some View {
        GeometryReader { (g: GeometryProxy) in
            let pull: CGFloat = max(0, g.frame(in: .scrollView).minY)
            let fade = LinearGradient(stops: [.init(color: .clear, location: 0.5), .init(color: Theme.bg, location: 1)], startPoint: .top, endPoint: .bottom)
            Color(white: 0.1)
                .frame(width: g.size.width, height: 190 + pull)
                .overlay { Art(url: banner, px: 1400) }
                .clipped()
                .overlay(fade)
                .offset(y: -pull)
        }
        .frame(height: 190)
        .padding(.bottom, -64)
        .transition(.opacity)
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: 22) {
            // who you are
            HStack(spacing: 14) {
                face
                who
                Spacer(minLength: 0)
            }
            earned
            yearTiles
            recentRow
            if !clipbook.clips.isEmpty { clipsRow }
            links
        }
        .padding(Theme.pad)
        .padding(.bottom, 20)
        .frame(maxWidth: 760)
        .frame(maxWidth: .infinity)
    }

    var body: some View {
        ScrollView {
            if let banner { bannerView(banner) }
            content
        }
        .background(Theme.bg)
        // (with a banner the page starts under the clock, like anyone's page)
        .ignoresSafeArea(edges: banner != nil ? .top : [])
        .toolbarBackground(.hidden, for: .navigationBar)
        .navigationTitle(banner != nil ? "" : "Me")
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { Router.shared.settings = true } label: { Image(systemName: "gearshape.fill") }.accessibilityLabel("Settings")
            }
        }
        .task { await friends.refresh() }
        .task(id: account.discord?.id ?? "") {
            guard let d = account.discord else { mine = nil; return }
            mine = await Crew.shared.page(CrewPerson(id: d.id, name: d.name, avatar: d.avatar))
        }
        // (shown to others: kept up to date as the list changes)
        .task(id: lib.myList.count) { if listOpen { await Crew.shared.publishList() } }
        // the genre you watch most (it's a badge on your page): worked out from the last things you watched
        .task(id: history.recent(1).first?.id ?? "") {
            guard account.isPerson || account.discord != nil else { return }
            var n: [String: Int] = [:]
            for w in history.recent(24) where w.id.hasPrefix("tt") {
                guard let d = try? await Cinemeta.shared.meta(w.type, w.id) else { continue }
                for g in (d.genres ?? []).prefix(2) { n[g, default: 0] += 1 }
            }
            // (it has to be a real lean, not a tie between everything)
            guard let top = n.max(by: { $0.value < $1.value }), top.value >= 5, top.key != UserDefaults.standard.string(forKey: "profile.fan") else { return }
            UserDefaults.standard.set(top.key, forKey: "profile.fan")
            await Crew.shared.publishList(fan: top.key)
        }
        .task(id: account.discord?.id ?? "") {
            guard let d = account.discord else { banner = nil; UserDefaults.standard.removeObject(forKey: "me.banner"); return }
            guard let page = await Crew.shared.page(CrewPerson(id: d.id, name: d.name, avatar: d.avatar)) else { return }
            let url = page.bannerURL
            if url != banner { withAnimation(.easeInOut(duration: 0.3)) { banner = url } }
            UserDefaults.standard.set(url, forKey: "me.banner")
        }
        .sheet(isPresented: $naming) { NameSheet().task { await friends.refresh(force: true) } }
        .fullScreenCover(isPresented: $wrapped) { WrappedView() }
    }

    private func tile(_ n: String, _ label: String, _ tint: Color) -> some View {
        VStack(spacing: 2) {
            Text(n).font(.title3.weight(.heavy)).monospacedDigit().foregroundStyle(tint).lineLimit(1).minimumScaleFactor(0.6)
            Text(label).font(.caption2).foregroundStyle(Theme.dim).lineLimit(1).minimumScaleFactor(0.7)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
        .background(tint.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func row(_ title: String, _ symbol: String, badge: String? = nil, locked: Bool = false, glow: Bool = false) -> some View {
        HStack {
            Label(title, systemImage: symbol).font(.headline)
            Spacer()
            if let badge {
                Text(badge).font(.footnote.weight(.bold)).foregroundStyle(.black).padding(.horizontal, 8).padding(.vertical, 3).background(GameTint.green, in: Capsule())
            }
            if locked { Label("Pro", systemImage: "lock.fill").font(.footnote.weight(.bold)).foregroundStyle(GameTint.gold) }
            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Theme.faint)
        }
        .padding(14)
        .foregroundStyle(.white)
        .background {
            RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.card)
            if glow {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(LinearGradient(colors: [GameTint.violet.opacity(0.25), GameTint.gold.opacity(0.12)], startPoint: .leading, endPoint: .trailing))
            }
        }
    }
}

/// A clip you kept: the title's wide art, where it starts and how long it runs.
struct ClipCard: View {
    let clip: SavedClip

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            ZStack(alignment: .bottomLeading) {
                Color.clear.frame(width: 210, height: 118)
                    .overlay {
                        // its own first frame, when the player took one; else the title's art
                        if let t = clip.thumb, let img = UIImage(contentsOfFile: t.path) {
                            Image(uiImage: img).resizable().scaledToFill()
                        } else {
                            Art(url: clip.meta.backdropURL, fallback: clip.meta.posterURL)
                        }
                    }
                    .clipped()
                    .footBlur(0.3, darken: 0.2)
                SmallLogo(meta: clip.meta, maxWidth: 92, maxHeight: 32, onArt: true).padding(9)
                Label("\(clip.length)s", systemImage: "scissors")
                    .font(.caption2.weight(.bold))
                    .padding(.horizontal, 7).frame(height: 22)
                    .glass(Capsule())
                    .padding(8)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
            }
            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            Text([clip.code, clip.clock].compactMap { $0 }.joined(separator: " · "))
                .font(.caption).foregroundStyle(Theme.dim).lineLimit(1).monospacedDigit()
        }
        .frame(width: 210, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Clip from \(clip.meta.name)")
    }
}

/// Something you watched lately: its artwork with its logo, and when.
struct RecentCard: View {
    let watched: WatchedTitle
    private var meta: MetaPreview { MetaPreview(id: watched.id, type: watched.type, name: watched.name) }
    /// where you left it, when you haven't finished it: (how far 0…1, "S2:E5", "38m left")
    private var unfinished: (fraction: Double, spot: String?, left: String?)? {
        guard let p = Library.shared.resume(watched.id), !p.finished, p.fraction > 0.01 else { return nil }
        let spot = p.season.flatMap { s in p.episode.map { "S\(s):E\($0)" } }
        var left: String?
        if p.duration > 0 {
            let m = max(1, Int(((p.duration - p.position) / 60).rounded()))
            left = m >= 60 ? "\(m / 60)h \(m % 60)m left" : "\(m)m left"
        } else {
            left = "\(Int((1 - p.fraction) * 100))% left"
        }
        return (p.fraction, spot, left)
    }

    @State private var rating: Reviews?

    /// what's next with it, in a glass button on its corner: carry on, the next episode, or rate it
    @ViewBuilder private var action: some View {
        let p = Library.shared.resume(watched.id)
        if unfinished != nil {
            glassButton("play.fill", "Continue") { play(next: false) }
        } else if watched.type == .series, p != nil {
            glassButton("forward.end.fill", "Play next") { play(next: true) }
        } else {
            glassButton("star", "Rate") {
                if Account.shared.isPerson { rating = Reviews(meta) } else { Router.shared.settings = true }
            }
        }
    }
    private func glassButton(_ symbol: String, _ title: String, _ go: @escaping () -> Void) -> some View {
        Button(action: go) {
            Label(title, systemImage: symbol)
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 10).frame(height: 28)
                .glass(Capsule())
                .environment(\.colorScheme, .dark)
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
    }
    private func play(next: Bool) {
        Task {
            guard let m = try? await Cinemeta.shared.meta(watched.type, watched.id) else { return }
            if next { await Playback.shared.play(m, episode: Playback.shared.upNext(m)) } else { await Playback.shared.play(m) }
        }
    }

    var body: some View {
        TitleLink(meta) {
            VStack(alignment: .leading, spacing: 0) {
                ZStack(alignment: .bottomLeading) {
                    Color.clear.frame(width: 224, height: 124)
                        .overlay { CleanArt(meta: meta) }
                        .clipped()
                        .footBlur(0.18, darken: 0.14)
                    SmallLogo(meta: meta, maxWidth: 104, maxHeight: 34, onArt: true).padding(9)
                }
                // (not finished: how far in, and how much is left)
                if let p = unfinished {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Color.white.opacity(0.22)
                            Color.white.frame(width: g.size.width * p.fraction)
                        }
                    }
                    .frame(width: 224, height: 3)
                }
                Text(unfinished.map { [$0.spot, $0.left].compactMap { $0 }.joined(separator: " \u{2022} ") } ?? watched.at.formatted(.relative(presentation: .named)).capitalized)
                    .font(.footnote).foregroundStyle(.white.opacity(0.85)).lineLimit(1)
                    .padding(.horizontal, 10).frame(width: 224, height: 40, alignment: .leading)
                    .background(Color(white: 0.1))
            }
            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            // (the whole card opens the page, not just the pictures in it)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScale())
        .overlay(alignment: .topTrailing) { action.padding(7) }
        .contextMenu { TitleMenu(meta: meta) }
        .sheet(item: $rating) { r in WriteReview(reviews: r).task { await r.load() } }
        .accessibilityLabel("\(watched.name), watched \(watched.at.formatted(.relative(presentation: .named)))")
    }
}
extension Reviews: Identifiable {}
