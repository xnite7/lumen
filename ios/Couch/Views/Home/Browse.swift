// What Home's chips open: New & Hot (coming soon, what everyone's watching,
// the Top 10s), a category's own page, and what's new for you (the bell).

import SwiftUI

struct NewHotView: View {
    @State private var rows: [HomeView.ServerRow] = []
    @State private var pick = ""
    @State private var loading = true

    private func symbol(_ r: HomeView.ServerRow) -> String {
        r.kind == "soon" ? "popcorn.fill" : r.kind == "top10" ? "10.square.fill" : "flame.fill"
    }

    var body: some View {
        let on = rows.first { $0.key == pick } ?? rows.first
        ScrollView {
            LazyVStack(spacing: 18, pinnedViews: [.sectionHeaders]) {
                Section {
                    if let on {
                        ForEach(Array(on.items.enumerated()), id: \.element.id) { i, m in
                            HotCard(meta: m, rank: on.kind == "top10" ? i + 1 : nil, soon: on.kind == "soon")
                        }
                    } else if loading {
                        ProgressView().padding(.top, 80)
                    } else {
                        ContentUnavailableView("Nothing here right now", systemImage: "flame", description: Text("Add a source that can play any title and this fills up."))
                            .padding(.top, 60)
                    }
                } header: {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(rows) { r in
                                Button { withAnimation(.snappy) { pick = r.key } } label: {
                                    Label(r.kind == "row" ? "Everyone's Watching" : r.title, systemImage: symbol(r))
                                        .font(.subheadline.weight(.semibold))
                                        .padding(.horizontal, 14).frame(height: 38)
                                        .foregroundStyle(r.key == on?.key ? Color.black : .white)
                                        .glass(RoundedRectangle(cornerRadius: 10, style: .continuous), tint: r.key == on?.key ? .white.opacity(0.92) : nil)
                                }
                                .buttonStyle(PressScale())
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                        .padding(.vertical, 6)
                    }
                }
            }
            .padding(.bottom, 30)
        }
        .background(Theme.bg)
        .navigationTitle("New & Hot")
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .sensoryFeedback(.selection, trigger: pick)
        .task {
            struct R: Decodable { let rows: [HomeView.ServerRow] }
            let all = (try? await Net.json(URL(string: crewURL + "/rows")!, as: R.self))?.rows ?? []
            // coming soon first, then what's trending, then the Top 10s
            rows = all.filter { $0.kind == "soon" } + all.filter { $0.kind == "row" } + all.filter { $0.kind == "top10" }
            loading = false
        }
    }
}

/// A title, large: its wide art, its logo, what it's about, and Play / My List.
struct HotCard: View {
    let meta: MetaPreview
    var rank: Int?
    var soon = false
    @State private var about: String?
    @State private var lib = Library.shared

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            NavigationLink(value: meta) {
                Color.clear.aspectRatio(16 / 9, contentMode: .fit)
                    .overlay { Art(url: meta.backdropURL, fallback: meta.posterURL) }
                    .clipped()
                    .overlay(alignment: .topLeading) {
                        if let rank {
                            Text("\(rank)").font(.system(size: 34, weight: .heavy).width(.condensed))
                                .padding(.horizontal, 10).shadow(color: .black.opacity(0.6), radius: 6)
                        }
                    }
            }
            .buttonStyle(.plain)
            VStack(alignment: .leading, spacing: 8) {
                SmallLogo(meta: meta, maxWidth: 190, maxHeight: 50)
                if soon, !meta.year.isEmpty { Text("Coming \(meta.year)").font(.subheadline.weight(.semibold)) }
                if let about { Text(about).font(.subheadline).foregroundStyle(Theme.dim).lineLimit(3) }
                HStack(spacing: 10) {
                    if !soon {
                        Button {
                            Task { if let d = try? await Cinemeta.shared.meta(meta.type, meta.id) { await Playback.shared.play(d) } }
                        } label: { Label("Play", systemImage: "play.fill").font(.subheadline.weight(.bold)).padding(.horizontal, 18).frame(height: 38).background(.white, in: Capsule()).foregroundStyle(.black) }
                    }
                    Button {
                        let was = lib.inList(meta.id)
                        withAnimation(.snappy) { lib.toggleList(meta) }
                        HUD.show(was ? "bookmark.slash" : "bookmark.fill", was ? "Removed from My List" : "Saved to My List")
                    } label: {
                        Label(soon ? (lib.inList(meta.id) ? "On My List" : "Remind Me") : "My List", systemImage: soon ? (lib.inList(meta.id) ? "bell.fill" : "bell") : (lib.inList(meta.id) ? "checkmark" : "plus"))
                            .font(.subheadline.weight(.bold)).padding(.horizontal, 18).frame(height: 38)
                            .background(soon && !lib.inList(meta.id) ? AnyShapeStyle(.white) : AnyShapeStyle(Color(white: 0.2)), in: Capsule())
                            .foregroundStyle(soon && !lib.inList(meta.id) ? .black : .white)
                            .contentTransition(.symbolEffect(.replace))
                    }
                }
                .buttonStyle(PressScale())
                .padding(.top, 2)
            }
            .padding(.horizontal, 14)
            .padding(.bottom, 14)
        }
        .foregroundStyle(.white)
        .background(Color(white: 0.06))
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(.white.opacity(0.12), lineWidth: 1))
        .padding(.horizontal, Theme.pad)
        .contextMenu { TitleMenu(meta: meta) }
        .task(id: meta.id) {
            about = (try? await Cinemeta.shared.meta(meta.type, meta.id))?.description
        }
    }
}

/// A category's page: one of its titles large, then its films and its series.
struct CategoryView: View {
    let genre: String
    @State private var films: [MetaPreview] = []
    @State private var series: [MetaPreview] = []
    @State private var hero: MetaPreview?
    @State private var loading = true

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                if let hero {
                    Billboard(meta: hero)
                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                        .padding(.horizontal, Theme.pad)
                } else if loading {
                    ProgressView().frame(maxWidth: .infinity).padding(.top, 80)
                }
                if !films.isEmpty { Shelf(title: "\(genre) Movies") { ForEach(films) { PosterCard(meta: $0) } } }
                if !series.isEmpty { Shelf(title: "\(genre) Series") { ForEach(series) { PosterCard(meta: $0) } } }
                let rest = (films.dropFirst(12) + series.dropFirst(12)).shuffled().prefix(30)
                if !rest.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("More \(genre)").font(.rowTitle).padding(.horizontal, Theme.pad)
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)], spacing: 12) {
                            ForEach(Array(rest)) { m in
                                NavigationLink(value: m) {
                                    Art(url: m.posterURL).aspectRatio(2 / 3, contentMode: .fill)
                                        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                                }
                                .buttonStyle(PressScale())
                                .contextMenu { TitleMenu(meta: m) }
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                    }
                }
                if !loading, films.isEmpty, series.isEmpty {
                    ContentUnavailableView("Nothing in \(genre) right now", systemImage: "square.grid.2x2")
                }
            }
            .padding(.top, 8)
            .padding(.bottom, 30)
        }
        .background(Theme.bg)
        .navigationTitle(genre)
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .task {
            async let a = Cinemeta.shared.catalog(.movie, "top", genre: genre)
            async let b = Cinemeta.shared.catalog(.series, "top", genre: genre)
            films = (try? await a) ?? []
            series = (try? await b) ?? []
            hero = (films.prefix(6) + series.prefix(6)).randomElement()
            loading = false
        }
    }
}

/// The bell: friend requests, watch parties you haven't answered, episodes
/// that are out for shows on your list, and what friends said lately.
struct NotificationsView: View {
    @State private var friends = Friends.shared
    @State private var crew = Crew.shared
    @State private var coming = ComingUp.shared
    @State private var said: [Said] = []

    var body: some View {
        let out = coming.items.filter { $0.date <= .now }
        let invites = crew.parties.filter { $0.mine == nil }
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                if friends.incoming.isEmpty, invites.isEmpty, out.isEmpty, said.isEmpty {
                    ContentUnavailableView("You're all caught up", systemImage: "bell", description: Text("Friend requests, watch parties and new episodes show up here."))
                        .padding(.top, 80)
                }
                if !friends.incoming.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Friend requests").font(.rowTitle)
                        ForEach(friends.incoming) { f in
                            HStack(spacing: 12) {
                                AsyncImage(url: f.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Circle().fill(Color(white: 0.2)) }
                                    .frame(width: 40, height: 40).clipShape(Circle())
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(f.name).font(.subheadline.weight(.semibold))
                                    if let h = f.handle { Text("@\(h)").font(.caption).foregroundStyle(Theme.dim) }
                                }
                                Spacer()
                                Button("Accept") { Task { await friends.accept(f) } }
                                    .font(.footnote.weight(.bold)).padding(.horizontal, 14).frame(height: 32)
                                    .background(.white, in: Capsule()).foregroundStyle(.black)
                            }
                            .padding(12)
                            .background(Theme.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                    }
                    .padding(.horizontal, Theme.pad)
                }
                if !invites.isEmpty { PartiesSection(parties: invites) }
                if !out.isEmpty { ComingUpSection(items: out) }
                if !said.isEmpty {
                    Shelf(title: "What they're saying") {
                        ForEach(said.prefix(12)) { a in
                            NavigationLink(value: a.title) { ActivityCard(said: a) }.buttonStyle(PressScale()).foregroundStyle(.white)
                        }
                    }
                }
            }
            .padding(.vertical, 12)
        }
        .background(Theme.bg)
        .navigationTitle("For you")
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .task {
            await friends.refresh()
            await crew.refresh()
            await coming.refresh()
            said = await crew.said()
        }
    }
}
