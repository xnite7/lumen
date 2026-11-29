// Someone's page on the couch (couchers): what they're on, what they
// finished (with their score), their favourites, what they said and what's
// next on their list.

import SwiftUI

struct MemberView: View {
    let person: CrewPerson
    @State private var page: MemberPage?
    @State private var failed = false
    @State private var lists: [SharedList] = []

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                HStack(spacing: 14) {
                    AsyncImage(url: (page?.avatar ?? person.avatar).flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.2)) }
                        .frame(width: 72, height: 72).clipShape(Circle())
                    VStack(alignment: .leading, spacing: 4) {
                        Text(page?.name ?? person.name).font(.title2.weight(.heavy))
                        if let s = page?.stats.prefix(3), !s.isEmpty {
                            Text(s.map { "\($0.1) \($0.0)" }.joined(separator: " · ")).font(.footnote).foregroundStyle(Theme.dim)
                        }
                    }
                }
                .padding(.horizontal, Theme.pad)

                if let p = page {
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
                        VStack(alignment: .leading, spacing: 10) {
                            Text("What they said").font(.rowTitle)
                            ForEach(Array(p.said.prefix(12).enumerated()), id: \.offset) { _, a in
                                NavigationLink(value: a.0) {
                                    HStack(alignment: .top, spacing: 12) {
                                        Art(url: a.0.posterURL).frame(width: 46, height: 69).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                                        VStack(alignment: .leading, spacing: 4) {
                                            HStack(spacing: 6) {
                                                Text(a.0.name).font(.subheadline.weight(.semibold)).lineLimit(1)
                                                Spacer(minLength: 4)
                                                if let s = a.1, s > 0 { Stars(score: s).fixedSize() }
                                            }
                                            if let t = a.2 { Text(t).font(.footnote).foregroundStyle(.white.opacity(0.8)).lineLimit(5).multilineTextAlignment(.leading) }
                                        }
                                    }
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(12)
                                    .background(Theme.card, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                                }
                                .buttonStyle(PressScale())
                                .foregroundStyle(.white)
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                    }
                    if !p.plan.isEmpty { Shelf(title: "Next on their list") { ForEach(p.plan) { PosterCard(meta: $0) } } }
                    if !lists.isEmpty {
                        VStack(alignment: .leading, spacing: 10) {
                            Text("Lists").font(.rowTitle)
                            ForEach(lists) { l in
                                NavigationLink { SharedListView(id: l.id) } label: { ListCard(name: l.name, items: l.items, shared: true) }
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
            .padding(.vertical, 12)
        }
        .background(Theme.bg)
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .task {
            page = await Crew.shared.page(person)
            failed = page == nil
            lists = await ListShare.of(person.id)
        }
    }
}
