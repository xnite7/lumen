// Search: type a title, get a poster grid. Before you type: genres to browse.

import SwiftUI

struct SearchView: View {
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
                let q = query.trimmingCharacters(in: .whitespaces).lowercased()
                grid(q.isEmpty ? listed : listed.filter { $0.name.lowercased().contains(q) })
                    .padding(.top, 8)
            } else if query.trimmingCharacters(in: .whitespaces).isEmpty {
                browse
            } else if results.isEmpty && !searching {
                ContentUnavailableView.search(text: query).padding(.top, 60)
            } else {
                grid(results)
            }
        }
        .background(Theme.bg)
        .navigationTitle("Search")
        .topFade()
        .searchable(text: $query, isPresented: $typing, placement: .navigationBarDrawer(displayMode: .always), prompt: "Movies and series")
        .searchFocused($focused)
        .onAppear {
            // straight into the field, keyboard up
            typing = true
            focused = true
            Task { try? await Task.sleep(for: .milliseconds(350)); if query.isEmpty { typing = true; focused = true } }
        }
        .autocorrectionDisabled()
        .overlay { if searching && results.isEmpty { ProgressView() } }
        .task(id: sources.stamp) {
            var seen = Set<String>()
            listed = await sources.listed().flatMap(\.items).filter { seen.insert($0.id).inserted }
        }
        .task(id: query) {
            let q = query.trimmingCharacters(in: .whitespaces)
            guard sources.openEnded, q.count >= 2 else { results = []; return }
            searching = true
            try? await Task.sleep(for: .milliseconds(300)) // wait for typing to settle
            guard !Task.isCancelled else { return }
            let r = await Cinemeta.shared.search(q)
            guard !Task.isCancelled else { return }
            results = r
            searching = false
        }
    }

    private func grid(_ items: [MetaPreview]) -> some View {
        LazyVGrid(columns: cols, spacing: 12) {
            ForEach(items) { m in
                NavigationLink(value: m) {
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

    private var browse: some View {
        VStack(alignment: .leading, spacing: 16) {
            Picker("", selection: $kind) {
                Text("Movies").tag(Kind.movie)
                Text("Series").tag(Kind.series)
            }
            .pickerStyle(.segmented)
            .padding(.horizontal, Theme.pad)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(genreList, id: \.self) { g in
                        Button { withAnimation(.snappy) { genre = genre == g ? nil : g } } label: {
                            Text(g)
                                .font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 14)
                                .frame(height: 34)
                                .foregroundStyle(genre == g ? .black : .white)
                                .background(genre == g ? AnyShapeStyle(.white) : AnyShapeStyle(Theme.card), in: Capsule())
                        }
                    }
                }
                .padding(.horizontal, Theme.pad)
            }
            if genreItems.isEmpty {
                ProgressView().frame(maxWidth: .infinity).padding(.top, 40)
            } else {
                grid(genreItems)
            }
        }
        .padding(.top, 8)
        .task(id: "\(kind.rawValue)|\(genre ?? "")") {
            genreItems = []
            genreItems = (try? await Cinemeta.shared.catalog(kind, "top", genre: genre)) ?? []
        }
    }
}
