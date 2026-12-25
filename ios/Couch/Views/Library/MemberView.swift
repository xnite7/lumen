// Someone's page on the couch (couchers): what they're on, what they
// finished (with their score), their favourites, what they said and what's
// next on their list.

import SwiftUI
import TipKit

struct MemberView: View {
    let person: CrewPerson
    @State private var notes = Notes.shared
    @State private var page: MemberPage?
    @State private var failed = false
    @State private var lists: [SharedList] = []
    @State private var match: Taste.Match?
    @State private var ring = false
    /// what you and they would both like (only when you've watched together)
    @State private var duo: [MetaPreview] = []

    /// What tops the page: the one they picked if they have it, else the other.
    private var bannerURL: URL? { page?.bannerURL }

    /// The banner stays at the top of the screen: pulled down, more of it
    /// shows until it's all there, and only then does it grow.
    private var header: some View {
        let h: CGFloat = 172
        return VStack(alignment: .leading, spacing: 0) {
            GeometryReader { g in
                let pull = max(0, g.frame(in: .scrollView).minY)
                Color(white: 0.1)
                    .frame(width: g.size.width, height: h + pull)
                    .overlay { if let u = bannerURL { Art(url: u).transition(.opacity) } }
                    .clipped()
                    .overlay(LinearGradient(stops: [.init(color: .clear, location: 0.55), .init(color: Theme.bg, location: 1)], startPoint: .top, endPoint: .bottom))
                    .offset(y: -pull)
            }
            .frame(height: h)
            HStack(alignment: .bottom, spacing: 14) {
                AsyncImage(url: (page?.avatar ?? person.avatar).flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.2)) }
                    .frame(width: 76, height: 76).clipShape(Circle())
                    .overlay(Circle().stroke(Theme.bg, lineWidth: 3))
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Text(page?.name ?? person.name).font(.title2.weight(.heavy)).lineLimit(1)
                        if Crew.shared.couchers.contains(person.id) { ProBadge(size: 17) }
                        // the endless champion: the purple crown, beside the Pro star
                        if page?.crowned == true { ChampBadge(size: 16) }
                    }
                    if let s = page?.stats.prefix(3), !s.isEmpty {
                        Text(s.map { "\($0.1) \($0.0)" }.joined(separator: " · ")).font(.footnote).foregroundStyle(Theme.dim).lineLimit(1)
                    }
                }
                .padding(.bottom, 4)
            }
            .padding(.horizontal, Theme.pad)
            .padding(.top, -40)
            // what they've earned
            if let b = page?.badges, !b.isEmpty {
                BadgePills(badges: b)
                    .padding(.horizontal, Theme.pad)
                    .padding(.top, 12)
            }
        }
        .animation(.easeInOut(duration: 0.3), value: bannerURL)
        .animation(.spring(duration: 0.5, bounce: 0.35), value: page?.crowned)
    }

    /// How alike we are: a ring that fills to the match, and the word for it.
    private func tasteCard(_ m: Taste.Match) -> some View {
        HStack(spacing: 16) {
            ZStack {
                Circle().stroke(.white.opacity(0.12), lineWidth: 6)
                Circle().trim(from: 0, to: ring ? CGFloat(m.pct) / 100 : 0)
                    .stroke(GameTint.gold, style: StrokeStyle(lineWidth: 6, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                Text("\(m.pct)%").font(.system(size: 20, weight: .black)).monospacedDigit()
            }
            .frame(width: 74, height: 74)
            VStack(alignment: .leading, spacing: 3) {
                Text("TASTE MATCH").font(.caption2.weight(.semibold)).foregroundStyle(Theme.faint)
                Text(m.word).font(.title3.weight(.black))
                Text("you've both watched \(m.both)").font(.footnote).foregroundStyle(Theme.dim)
            }
            Spacer(minLength: 0)
        }
        .padding(16)
        .glass(RoundedRectangle(cornerRadius: 22, style: .continuous))
        .padding(.horizontal, Theme.pad)
        .onAppear { withAnimation(.easeOut(duration: 0.9).delay(0.15)) { ring = true } }
        .transition(.opacity.combined(with: .scale(scale: 0.96)))
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Taste match \(m.pct) percent, \(m.word)")
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                header
                if let m = match { tasteCard(m) }
                // can't agree on what to watch
                if person.id != Account.shared.personId, Friends.shared.friends.contains(where: { $0.id == person.id }) {
                    NavigationLink(value: Page.pickWith(person)) {
                        HStack(spacing: 12) {
                            Image(systemName: "rectangle.stack.fill").font(.system(size: 18, weight: .semibold)).frame(width: 30)
                            Text("Pick Something Together").font(.subheadline.weight(.semibold))
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.footnote.weight(.bold)).foregroundStyle(Theme.faint)
                        }
                        .padding(14)
                        .background(Theme.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }
                    .buttonStyle(PressScale())
                    .foregroundStyle(.white)
                    .padding(.horizontal, Theme.pad)
                }

                if let p = page {
                    // their game, and a dare
                    if p.bestRun > 0 || p.today != nil {
                        Button { Router.shared.tab = .play; Router.shared.clips.append(Page.game) } label: {
                            HStack(spacing: 14) {
                                Image(systemName: "gamecontroller.fill").font(.title3).foregroundStyle(GameTint.gold).frame(width: 30)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(p.today.map { "Scored \($0.formatted()) on today's five" } ?? "Best endless run: \(p.bestRun.formatted())").font(.subheadline.weight(.semibold))
                                    Text(p.today != nil ? "Think you can score higher?" : "Can you outlast them?").font(.footnote).foregroundStyle(Theme.dim)
                                }
                                Spacer(minLength: 0)
                                Text("Play").font(.subheadline.weight(.bold)).foregroundStyle(.black).padding(.horizontal, 14).frame(height: 32).background(.white, in: Capsule())
                            }
                            .padding(14)
                            .background(Theme.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                        }
                        .buttonStyle(PressScale())
                        .foregroundStyle(.white)
                        .padding(.horizontal, Theme.pad)
                    }
                    if let m = match {
                        if !m.bothLoved.isEmpty { Shelf(title: "You both loved") { ForEach(m.bothLoved) { PosterCard(meta: $0) } } }
                        if !m.forYou.isEmpty { Shelf(title: "\(p.name) loved, you haven't seen") { ForEach(m.forYou) { PosterCard(meta: $0) } } }
                    }
                    if !p.watching.isEmpty { Shelf(title: "Currently watching") { ForEach(p.watching) { ReachCard(meta: $0, reach: p.reach[$0.id], given: p.spot[$0.id], pct: p.pct[$0.id]) } } }
                    if !p.recent.isEmpty {
                        Shelf(title: "Recently finished") {
                            ForEach(Array(p.recent.enumerated()), id: \.offset) { _, r in
                                VStack(spacing: 4) {
                                    PosterCard(meta: r.0)
                                    if let s = r.1, s > 0 { Stars(score: s, size: 9) }
                                }
                            }
                        }
                    }
                    if !p.favs.isEmpty { Shelf(title: "Favourites") { ForEach(p.favs) { PosterCard(meta: $0) } } }
                    if !p.said.isEmpty {
                        // small cards, two lines of them, swiped sideways
                        let said = Array(p.said.prefix(20))
                        VStack(alignment: .leading, spacing: 10) {
                            Text("Activities").font(.rowTitle).padding(.horizontal, Theme.pad)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(alignment: .top, spacing: 10) {
                                    ForEach(Array(said.enumerated()), id: \.offset) { _, a in
                                        NavigationLink(value: a.0) { SaidCard(title: a.0, score: a.1, words: a.2) }
                                            .buttonStyle(PressScale())
                                            .foregroundStyle(.white)
                                    }
                                }
                                .padding(.horizontal, Theme.pad)
                                .scrollTargetLayout()
                            }
                            .scrollTargetBehavior(.viewAligned)
                            .scrollClipDisabled()
                        }
                    }
                    if !p.plan.isEmpty { Shelf(title: "Up next") { ForEach(p.plan) { PosterCard(meta: $0) } } }
                    if !p.list.isEmpty { Shelf(title: "\(p.name)'s List") { ForEach(p.list) { PosterCard(meta: $0) } } }
                    // only you see this: what the two of you would both like (from what you've watched together, and each of your tastes)
                    if duo.count >= 5 {
                        Shelf(title: "For you and \(p.name)") { ForEach(duo) { PosterCard(meta: $0) } }
                    }
                    if !lists.isEmpty {
                        VStack(alignment: .leading, spacing: 10) {
                            Text("Lists").font(.rowTitle)
                            ForEach(lists) { l in
                                NavigationLink(value: Page.shared(l.id)) { ListCard(name: l.name, items: l.items, shared: true) }
                                    .buttonStyle(PressScale())
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                    }
                    if p.watching.isEmpty && p.recent.isEmpty && p.favs.isEmpty && p.said.isEmpty && p.plan.isEmpty {
                        ContentUnavailableView("Nothing to show yet", systemImage: "sofa", description: Text("\(p.name) hasn't shared anything."))
                    }
                } else if failed {
                    ContentUnavailableView("couldn't load this page", systemImage: "wifi.slash")
                } else {
                    CouchLoader().frame(maxWidth: .infinity).padding(.top, 40)
                }
            }
            .padding(.bottom, 12)
        }
        .background(Theme.bg)
        .ignoresSafeArea(edges: .top)
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .toolbar {
            // the bell: a notification when they sit down to watch something
            if person.id != Account.shared.personId, Account.shared.isPerson {
                ToolbarItem(placement: .topBarTrailing) {
                    let on = notes.bells.contains(person.id)
                    Button {
                        Task { await notes.bell(person, !on) }
                    } label: {
                        Image(systemName: on ? "bell.fill" : "bell").contentTransition(.symbolEffect(.replace))
                    }
                    .popoverTip(BellTip(), arrowEdge: .top)
                    .accessibilityLabel(on ? "Stop notifying me when \(person.name) watches something" : "Notify me when \(person.name) watches something")
                }
            }
        }
        .task {
            if Crew.shared.couchers.isEmpty, Account.shared.crew { _ = await Crew.shared.people() }
            page = await Crew.shared.page(person)
            // (a friend who isn't sharing a page: their name and the lists they made public)
            if page == nil, !person.id.allSatisfy(\.isNumber) { page = MemberPage(name: person.name, avatar: person.avatar) }
            failed = page == nil
            if person.id != Account.shared.personId, let b = await Crew.shared.buddies().first(where: { $0.id == person.id }), !b.together.isEmpty {
                duo = await TogetherTaste.picks(with: b)
            }
            if person.id != Account.shared.personId, let mine = await Crew.shared.myTaste(), let theirs = page?.taste {
                withAnimation(.spring(duration: 0.5)) { match = mine.match(theirs) }
            }
            lists = await ListShare.of(person.id)
        }
    }
}

/// One thing someone said, small: the poster, the title, their stars and a
/// couple of lines. A score with no words is just the poster and the stars.
struct SaidCard: View {
    let title: MetaPreview
    let score: Int?
    let words: String?

    var body: some View {
        Group {
            if let w = words {
                HStack(alignment: .top, spacing: 9) {
                    Art(url: title.posterURL).frame(width: 44, height: 66).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                    VStack(alignment: .leading, spacing: 3) {
                        Text(title.name).font(.footnote.weight(.semibold)).lineLimit(1)
                        if let s = score, s > 0 { Stars(score: s, size: 9) }
                        Text(w).font(.caption).foregroundStyle(.white.opacity(0.75)).lineLimit(2).multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    Spacer(minLength: 0)
                }
                .frame(width: 214, height: 66, alignment: .topLeading)
            } else {
                VStack(spacing: 5) {
                    Art(url: title.posterURL).frame(width: 44, height: 66).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                    if let s = score, s > 0 { Stars(score: s, size: 8) }
                }
            }
        }
        .padding(8)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 13, style: .continuous))
        .accessibilityElement(children: .combine)
        .accessibilityLabel(title.name)
    }
}

/// A series someone is in the middle of: the poster, and under it where
/// they've got to (season of seasons, episode of that season's) with a line
/// for how much of the whole show that is.
struct ReachCard: View {
    let meta: MetaPreview
    let reach: (Int, Int)?
    /// "S2 · E5", when their couch says which episode
    var given: String? = nil
    /// how much of a film is watched, 0…100
    var pct: Int? = nil
    @State private var spot: String?
    private let width: CGFloat = 108

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            PosterCard(meta: meta, width: width)
            if let r = reach {
                ProgressBar(value: Double(r.0) / Double(max(1, r.1))).frame(height: 3).clipShape(Capsule())
            } else if let pct {
                ProgressBar(value: Double(pct) / 100).frame(height: 3).clipShape(Capsule())
            }
            if let line = spot ?? given ?? pct.map({ "\($0)% watched" }) ?? reach.map({ "\($0.0) of \($0.1) episodes" }) {
                Text(line).font(.caption2.weight(.medium)).foregroundStyle(Theme.dim).lineLimit(1).monospacedDigit()
                    .frame(width: width, alignment: .leading)
            }
        }
        // (no narrower than the poster: a narrower card let the posters run into each other)
        .frame(minWidth: width, alignment: .leading)
        .fixedSize(horizontal: true, vertical: false)
        .task(id: meta.id) {
            guard meta.type == .series, let m = try? await Cinemeta.shared.meta(.series, meta.id) else { return }
            let all = (m.videos ?? []).filter { ($0.season ?? 0) > 0 }
                .sorted { ($0.season ?? 0, $0.episode ?? 0) < ($1.season ?? 0, $1.episode ?? 0) }
            let seasons = Set(all.compactMap(\.season)).count
            var s: Int?, e: Int?
            if let g = given {
                // "S2 · E5" from their couch
                let n = g.split(whereSeparator: { !$0.isNumber }).compactMap { Int($0) }
                if n.count == 2 { s = n[0]; e = n[1] }
            } else if let r = reach, r.0 > 0, r.0 <= all.count {
                // the episode they're on: count through the ones that are out, in order
                s = all[r.0 - 1].season
                e = all[r.0 - 1].episode
            }
            guard let s, let e else { return }
            let inSeason = all.filter { $0.season == s }.count
            spot = "S\(s)/\(max(seasons, s)) · E\(e)/\(max(inSeason, e))"
        }
        .accessibilityElement(children: .combine)
    }
}
