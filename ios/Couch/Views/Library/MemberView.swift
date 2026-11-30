// Someone's page on the couch (couchers): what they're on, what they
// finished (with their score), their favourites, what they said and what's
// next on their list.

import SwiftUI

struct MemberView: View {
    let person: CrewPerson
    @State private var page: MemberPage?
    @State private var failed = false
    @State private var lists: [SharedList] = []
    @State private var match: Taste.Match?
    @State private var ring = false

    /// What tops the page: the one they picked if they have it, else the other.
    private var bannerURL: URL? {
        let discord = page?.banner.flatMap(URL.init(string:))
        let top = page?.taste.top?.backdropURL
        return page?.bannerPick == "top" ? (top ?? discord) : (discord ?? top)
    }

    private var header: some View {
        ZStack(alignment: .bottomLeading) {
            Color(white: 0.1)
                .frame(maxWidth: .infinity)
                .frame(height: 230)
                .overlay { if let u = bannerURL { Art(url: u).transition(.opacity) } }
                .clipped()
                .footBlur(0.6)
            HStack(alignment: .bottom, spacing: 14) {
                AsyncImage(url: (page?.avatar ?? person.avatar).flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.2)) }
                    .frame(width: 76, height: 76).clipShape(Circle())
                    .overlay(Circle().stroke(Theme.bg, lineWidth: 3))
                VStack(alignment: .leading, spacing: 4) {
                    Text(page?.name ?? person.name).font(.title2.weight(.heavy)).lineLimit(1)
                    if let s = page?.stats.prefix(3), !s.isEmpty {
                        Text(s.map { "\($0.1) \($0.0)" }.joined(separator: " · ")).font(.footnote).foregroundStyle(Theme.dim).lineLimit(1)
                    }
                }
                .padding(.bottom, 6)
            }
            .padding(.horizontal, Theme.pad)
        }
        .animation(.easeInOut(duration: 0.3), value: bannerURL)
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

                if let p = page {
                    if let m = match {
                        if !m.bothLoved.isEmpty { Shelf(title: "You both loved") { ForEach(m.bothLoved) { PosterCard(meta: $0) } } }
                        if !m.forYou.isEmpty { Shelf(title: "\(p.name) loved, you haven't seen") { ForEach(m.forYou) { PosterCard(meta: $0) } } }
                    }
                    if !p.watching.isEmpty { Shelf(title: "In the middle of") { ForEach(p.watching) { PosterCard(meta: $0) } } }
                    if !p.recent.isEmpty {
                        Shelf(title: "Finished lately") {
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
                            Text("What they said").font(.rowTitle).padding(.horizontal, Theme.pad)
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
                    if !p.plan.isEmpty { Shelf(title: "Next on their list") { ForEach(p.plan) { PosterCard(meta: $0) } } }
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
                    ProgressView().frame(maxWidth: .infinity).padding(.top, 40)
                }
            }
            .padding(.bottom, 12)
        }
        .background(Theme.bg)
        .ignoresSafeArea(edges: .top)
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .task {
            page = await Crew.shared.page(person)
            failed = page == nil
            if person.id != Account.shared.discord?.id, let mine = await Crew.shared.myTaste(), let theirs = page?.taste {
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
