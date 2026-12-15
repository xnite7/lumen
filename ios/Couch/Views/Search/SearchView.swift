// Search: type a title, get a poster grid. Before you type: genres to browse.

import SwiftUI

struct SearchView: View {
    /// set when Home shows the results under its own floating search bar:
    /// the words come from there, and this draws no bar or title of its own
    var afloat: Binding<String>? = nil
    private var q0: String { afloat?.wrappedValue ?? query }
    @State private var typing = true
    @FocusState private var focused: Bool
    @State private var query = ""
    @State private var results: [MetaPreview] = []
    @State private var searching = false
    @State private var genre: String?
    @State private var genreItems: [MetaPreview] = []
    @State private var kind: Kind = .movie
    @State private var sources = Sources.shared
    @State private var listed: [MetaPreview] = []
    /// what you've searched for lately (newest first, a dozen at most)
    @AppStorage("search.recent") private var recentRaw = ""
    private var recent: [String] { recentRaw.split(separator: "\n").map(String.init) }
    private func remember(_ q: String) {
        var r = recent.filter { $0.lowercased() != q.lowercased() }
        r.insert(q, at: 0)
        recentRaw = r.prefix(12).joined(separator: "\n")
    }
    private func setQuery(_ q: String) { if let afloat { afloat.wrappedValue = q } else { query = q } }

    private let cols = [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)]

    var body: some View {
        ScrollView {
            if !sources.any {
                ContentUnavailableView {
                    Label("Nothing to search yet", systemImage: "server.rack")
                } description: {
                    Text("Add a source in Settings and what it has shows up here.")
                }
                .padding(.top, 80)
            } else if !sources.openEnded {
                // sources that list what they have: search inside that
                let q = q0.trimmingCharacters(in: .whitespaces).lowercased()
                grid(q.isEmpty ? listed : listed.filter { $0.name.lowercased().contains(q) })
                    .padding(.top, 8)
            } else if q0.trimmingCharacters(in: .whitespaces).isEmpty {
                browse
            } else if results.isEmpty && !searching {
                ContentUnavailableView.search(text: q0).padding(.top, 60)
            } else {
                list(results).padding(.top, 8)
            }
        }
        .scrollDismissesKeyboard(.immediately)
        .modifier(OwnBar(on: afloat == nil, query: $query, typing: $typing, focused: $focused))
        .autocorrectionDisabled()
        .overlay { if searching && results.isEmpty { ProgressView() } }
        .task(id: sources.stamp) {
            var seen = Set<String>()
            listed = await sources.listed().flatMap(\.items).filter { seen.insert($0.id).inserted }
        }
        .task(id: q0) {
            let q = q0.trimmingCharacters(in: .whitespaces)
            guard sources.openEnded, q.count >= 2 else { results = []; return }
            searching = true
            try? await Task.sleep(for: .milliseconds(300)) // wait for typing to settle
            guard !Task.isCancelled else { return }
            let r = await Cinemeta.shared.search(q)
            guard !Task.isCancelled else { return }
            results = r
            searching = false
            // kept once you've stopped typing for a bit and it found something
            try? await Task.sleep(for: .seconds(1.2))
            if !Task.isCancelled, !r.isEmpty { remember(q) }
        }
    }

    private func grid(_ items: [MetaPreview]) -> some View {
        LazyVGrid(columns: cols, spacing: 12) {
            ForEach(items) { m in
                TitleLink(m) {
                    Art(url: m.posterURL)
                        .aspectRatio(2 / 3, contentMode: .fill)
                        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                }
                .buttonStyle(PressScale())
                .contextMenu { TitleMenu(meta: m) }
                .accessibilityLabel(m.name)
            }
        }
        .padding(.horizontal, Theme.pad)
        .padding(.bottom, 30)
    }

    /// Titles as lines: a wide picture, the name, and Play.
    private func list(_ items: [MetaPreview]) -> some View {
        LazyVStack(spacing: 10) {
            ForEach(items) { m in
                TitleLink(m) {
                    HStack(spacing: 14) {
                        Color.clear.frame(width: 138, height: 78)
                            .overlay { CleanArt(meta: m) }
                            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                        VStack(alignment: .leading, spacing: 3) {
                            Text(m.name).font(.subheadline.weight(.semibold)).lineLimit(2).multilineTextAlignment(.leading)
                            Text([m.type == .movie ? "Movie" : "Series", m.year].filter { !$0.isEmpty }.joined(separator: " · "))
                                .font(.caption).foregroundStyle(Theme.dim)
                        }
                        Spacer(minLength: 6)
                        Button {
                            Task { if let d = try? await Cinemeta.shared.meta(m.type, m.id) { await Playback.shared.play(d) } }
                        } label: {
                            Image(systemName: "play.fill").font(.system(size: 13, weight: .bold))
                                .frame(width: 38, height: 38)
                                .overlay(Circle().strokeBorder(.white.opacity(0.85), lineWidth: 1.8))
                        }
                        .accessibilityLabel("Play \(m.name)")
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
                .contextMenu { TitleMenu(meta: m) }
            }
        }
        .padding(.horizontal, Theme.pad)
        .padding(.bottom, 30)
    }

    private var browse: some View {
        VStack(alignment: .leading, spacing: 18) {
            if !recent.isEmpty {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Text("Recent Searches").font(.rowTitle)
                        Spacer()
                        Button("Clear") { withAnimation(.snappy) { recentRaw = "" } }
                            .font(.subheadline.weight(.semibold)).foregroundStyle(.white.opacity(0.6))
                    }
                    .padding(.horizontal, Theme.pad)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(recent, id: \.self) { r in
                                Button { setQuery(r) } label: {
                                    Label(r, systemImage: "clock.arrow.circlepath")
                                        .font(.subheadline.weight(.medium))
                                        .padding(.horizontal, 14).frame(height: 36)
                                        .background(Theme.card, in: Capsule())
                                        .overlay(Capsule().strokeBorder(.white.opacity(0.12), lineWidth: 1))
                                }
                                .buttonStyle(PressScale())
                                .contextMenu {
                                    Button("Remove", systemImage: "trash", role: .destructive) {
                                        recentRaw = recent.filter { $0 != r }.joined(separator: "\n")
                                    }
                                }
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                    }
                }
            }
            Text("More to Explore").font(.rowTitle).padding(.horizontal, Theme.pad)
            // two lines of things to look for, swiped sideways
            ScrollView(.horizontal, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(0..<2, id: \.self) { line in
                        HStack(spacing: 8) {
                            ForEach(Array(explore.enumerated()).filter { $0.offset % 2 == line }, id: \.offset) { _, x in
                                let on = genre == x.genre && kind == x.kind
                                Button {
                                    withAnimation(.snappy) {
                                        if on { genre = nil } else { genre = x.genre; kind = x.kind }
                                    }
                                } label: {
                                    Label(x.label, systemImage: "magnifyingglass")
                                        .font(.subheadline.weight(.medium))
                                        .padding(.horizontal, 14)
                                        .frame(height: 38)
                                        .foregroundStyle(on ? .black : .white)
                                        .background(on ? AnyShapeStyle(.white) : AnyShapeStyle(Theme.card), in: Capsule())
                                        .overlay(Capsule().strokeBorder(.white.opacity(on ? 0 : 0.12), lineWidth: 1))
                                }
                                .buttonStyle(PressScale())
                            }
                        }
                    }
                }
                .padding(.horizontal, Theme.pad)
            }
            Text(genre.map { "\($0) \(kind.label)" } ?? "Trending Now").font(.rowTitle).padding(.horizontal, Theme.pad)
            if genreItems.isEmpty {
                CouchLoader().frame(maxWidth: .infinity).padding(.top, 40)
            } else {
                list(Array(genreItems.prefix(40)))
            }
        }
        .padding(.top, 8)
        .task(id: "\(kind.rawValue)|\(genre ?? "")") {
            genreItems = []
            if let g = genre {
                genreItems = (try? await Cinemeta.shared.catalog(kind, "top", genre: g)) ?? []
            } else {
                // a mix of what's popular: films and series, turn about
                async let a = Cinemeta.shared.catalog(.movie)
                async let b = Cinemeta.shared.catalog(.series)
                let (m, t) = ((try? await a) ?? [], (try? await b) ?? [])
                var mix: [MetaPreview] = []
                for i in 0..<max(m.count, t.count) { if i < m.count { mix.append(m[i]) }; if i < t.count { mix.append(t[i]) } }
                genreItems = mix
            }
        }
    }

    /// things to look for, as chips
    private var explore: [(label: String, genre: String, kind: Kind)] {
        [("action movies", "Action", .movie), ("anime", "Animation", .series), ("comedies", "Comedy", .movie), ("crime series", "Crime", .series),
         ("sci-fi", "Sci-Fi", .movie), ("thrillers", "Thriller", .movie), ("horror", "Horror", .movie), ("drama series", "Drama", .series),
         ("romance", "Romance", .movie), ("documentaries", "Documentary", .series), ("fantasy", "Fantasy", .movie), ("family", "Family", .movie),
         ("mystery", "Mystery", .series), ("reality TV", "Reality-TV", .series)]
    }
}

/// Search's own bar and title, for when it is a screen of its own.
private struct OwnBar: ViewModifier {
    let on: Bool
    @Binding var query: String
    @Binding var typing: Bool
    var focused: FocusState<Bool>.Binding

    func body(content: Content) -> some View {
        if on {
            content
                .background(Theme.bg)
                .navigationTitle("Search")
                .topFade()
                .searchable(text: $query, isPresented: $typing, placement: .navigationBarDrawer(displayMode: .always), prompt: "Movies and series")
                .searchFocused(focused)
                .onAppear {
                    // straight into the field, keyboard up
                    typing = true
                    focused.wrappedValue = true
                    Task { try? await Task.sleep(for: .milliseconds(350)); if query.isEmpty { typing = true; focused.wrappedValue = true } }
                }
        } else {
            content
        }
    }
}
