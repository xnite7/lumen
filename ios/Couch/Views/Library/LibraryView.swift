// My couch: what you're watching and what you saved.

import SwiftUI

struct LibraryView: View {
    @State private var lib = Library.shared
    @State private var crew = Crew.shared
    @State private var coming = ComingUp.shared
    @State private var friends = Friends.shared
    @State private var account = Account.shared
    @State private var people: [CrewPerson] = []
    private let cols = [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                // friends who aren't already in the crew row
                let fw = friends.watching.filter { f in !crew.watching.contains { $0.id == f.id } }
                if !fw.isEmpty { WatchingNowRow(members: fw, title: "Friends watching now") }
                if !crew.watching.isEmpty { WatchingNowRow(members: crew.watching) }
                if !crew.parties.isEmpty { PartiesSection(parties: crew.parties) }
                if !people.isEmpty {
                    Shelf(title: "The crew") {
                        ForEach(people) { p in
                            NavigationLink { MemberView(person: p) } label: {
                                VStack(spacing: 6) {
                                    AsyncImage(url: p.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: {
                                        Circle().fill(Color(white: 0.2)).overlay(Text(String(p.name.prefix(1)).uppercased()).font(.title3.weight(.bold)))
                                    }
                                    .frame(width: 64, height: 64).clipShape(Circle())
                                    .overlay { if crew.watching.contains(where: { $0.id == p.id }) { Circle().strokeBorder(GameTint.green, lineWidth: 2.5) } }
                                    Text(p.name).font(.caption.weight(.semibold)).lineLimit(1).frame(width: 76)
                                }
                            }
                            .buttonStyle(PressScale())
                            .foregroundStyle(.white)
                        }
                    }
                }
                if lib.continueWatching.isEmpty && lib.myList.isEmpty && crew.watching.isEmpty && crew.parties.isEmpty && !account.isPerson {
                    ContentUnavailableView {
                        Label("Nothing here yet", systemImage: "sofa")
                    } description: {
                        Text("Titles you save or start watching show up here.")
                    }
                    .padding(.top, 80)
                }
                if !lib.continueWatching.isEmpty {
                    Shelf(title: "Continue Watching") {
                        ForEach(lib.continueWatching, id: \.meta.id) { ContinueCard(p: $0) }
                    }
                }
                if !coming.items.isEmpty { ComingUpSection(items: coming.items) }
                if !lib.myList.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("My List").font(.rowTitle).padding(.horizontal, Theme.pad)
                        LazyVGrid(columns: cols, spacing: 12) {
                            ForEach(lib.myList) { m in
                                NavigationLink(value: m) {
                                    Art(url: m.posterURL)
                                        .aspectRatio(2 / 3, contentMode: .fill)
                                        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                                }
                                .buttonStyle(PressScale())
                                .contextMenu { TitleMenu(meta: m) }
                            }
                        }
                        .padding(.horizontal, Theme.pad)
                    }
                }
            }
            .padding(.vertical, 12)
        }
        .background(Theme.bg)
        .navigationTitle("My couch")
        .topFade()
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task {
            await crew.refresh()
            await friends.refresh()
            if account.crew, people.isEmpty { people = await crew.people() }
            await coming.refresh()
        }
        .refreshable {
            await crew.refresh(force: true)
            await friends.refresh(force: true)
            await coming.refresh(force: true)
            await Simkl.shared.sync(force: true)
        }
    }
}
