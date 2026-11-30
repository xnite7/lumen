// My Lists: what you saved. My List (it holds everything) as a grid, your
// own lists above it as cards, and what's coming up for the shows you follow.

import SwiftUI

struct MyListsView: View {
    @State private var lib = Library.shared
    @State private var coming = ComingUp.shared
    @State private var newList = false
    @State private var listName = ""
    private let cols = [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Text("Your lists").font(.rowTitle)
                        Spacer()
                        Button { listName = ""; newList = true } label: { Label("New", systemImage: "plus").font(.subheadline.weight(.semibold)) }
                    }
                    if lib.lists.isEmpty {
                        Text("Make a list (\"Halloween\", \"with dad\"), fill it from any title's save button, and make it public to share it.")
                            .font(.footnote).foregroundStyle(Theme.dim)
                    }
                    ForEach(lib.lists) { l in
                        NavigationLink(value: Page.list(l.id)) { ListCard(name: l.name, items: l.items, shared: l.shared) }
                            .buttonStyle(PressScale())
                    }
                }
                .padding(.horizontal, Theme.pad)

                if !coming.items.isEmpty { ComingUpSection(items: coming.items) }

                VStack(alignment: .leading, spacing: 10) {
                    HStack(alignment: .firstTextBaseline) {
                        Text("My List").font(.rowTitle)
                        Text("\(lib.myList.count)").font(.footnote.weight(.semibold)).foregroundStyle(Theme.faint)
                    }
                    .padding(.horizontal, Theme.pad)
                    if lib.myList.isEmpty {
                        Text("Tap the bookmark on any title and it lands here.")
                            .font(.footnote).foregroundStyle(Theme.dim).padding(.horizontal, Theme.pad)
                    }
                    LazyVGrid(columns: cols, spacing: 12) {
                        ForEach(lib.myList) { m in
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
                }
            }
            .padding(.vertical, 12)
        }
        .background(Theme.bg)
        .navigationTitle("My Lists")
        .topFade()
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task { await coming.refresh() }
        .refreshable {
            await coming.refresh(force: true)
            await Simkl.shared.sync(force: true)
        }
        .alert("New list", isPresented: $newList) {
            TextField("Halloween, with dad…", text: $listName)
            Button("Create") { if let l = lib.newList(listName) { HUD.show("text.badge.plus", "Made \"\(l.name)\"") } }
            Button("Cancel", role: .cancel) {}
        }
    }
}
