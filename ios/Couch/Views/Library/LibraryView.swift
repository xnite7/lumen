// My couch: the people. Who's watching now (join them), watch parties,
// the crew, what they said, the lists they made public, and your friends.

import SwiftUI

struct LibraryView: View {
    @State private var lib = Library.shared
    @State private var crew = Crew.shared
    @State private var friends = Friends.shared
    @State private var account = Account.shared
    @State private var people: [CrewPerson] = []
    @State private var said: [Said] = Remembered.get("said") ?? []
    @State private var past: [PastParty] = Remembered.get("past") ?? []
    @State private var shared: [SharedList] = Remembered.get("shared") ?? []

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                // friends who aren't already in the crew row
                let fw = friends.watching.filter { f in !crew.watching.contains { $0.id == f.id } }
                if !fw.isEmpty { WatchingNowRow(members: fw, title: "Friends watching now") }
                if !crew.watching.isEmpty { WatchingNowRow(members: crew.watching) }
                if !crew.theatre.isEmpty { TheatreCard(people: crew.theatre) }
                if !crew.parties.isEmpty { PartiesSection(parties: crew.parties) }
                // your crew: everyone with the couchers' role (when you have it too) and your friends, as one
                let mine: [CrewPerson] = people + friends.friends.filter { f in !people.contains { $0.id == f.id } }.map { CrewPerson(id: $0.id, name: $0.name, avatar: $0.avatar) }
                if !mine.isEmpty {
                    Shelf(title: "") {
                        ForEach(mine) { p in
                            NavigationLink(value: Page.member(p)) {
                                VStack(spacing: 6) {
                                    AsyncImage(url: p.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: {
                                        Circle().fill(Color(white: 0.2)).overlay(Text(String(p.name.prefix(1)).uppercased()).font(.title3.weight(.bold)))
                                    }
                                    .frame(width: 64, height: 64).clipShape(Circle())
                                    .overlay {
                                        if crew.watching.contains(where: { $0.id == p.id }) || friends.watching.contains(where: { $0.id == p.id }) { Circle().strokeBorder(GameTint.green, lineWidth: 2.5) }
                                    }
                                    .overlay(alignment: .bottomTrailing) { if crew.couchers.contains(p.id) { ProBadge(size: 18).offset(x: 2, y: 2) } }
                                    .overlay(alignment: .topTrailing) { if crew.champion == p.id { ChampBadge(size: 17).offset(x: 3, y: -3) } }
                                    Text(p.name).font(.caption.weight(.semibold)).lineLimit(1).frame(width: 76)
                                }
                            }
                            .buttonStyle(PressScale())
                            .foregroundStyle(.white)
                        }
                    }
                }
                // the get-togethers that happened: what you watched, and who was there
                if !past.isEmpty {
                    Shelf(title: "Watched together") { ForEach(past) { PastPartyCard(party: $0) } }
                }
                // what they said lately
                if !said.isEmpty {
                    Shelf(title: "Activities") {
                        ForEach(said.prefix(20)) { a in ActivityLink(said: a) }
                    }
                }
                // lists people made public
                if !shared.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Lists to explore").font(.rowTitle)
                        ForEach(shared) { l in
                            NavigationLink(value: Page.shared(l.id)) { ListCard(name: l.owner.isEmpty ? l.name : "\(l.name) · \(l.owner)", items: l.items, shared: true) }
                                .buttonStyle(PressScale())
                        }
                    }
                    .padding(.horizontal, Theme.pad)
                }
                // friends: who you have, and adding more
                VStack(alignment: .leading, spacing: 10) {
                    if account.isPerson {
                        NavigationLink(value: Page.friends) {
                            HStack(spacing: 12) {
                                Image(systemName: "person.badge.plus").font(.system(size: 18, weight: .semibold)).frame(width: 30)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text("Friends").font(.headline)
                                    Text(friends.friends.isEmpty ? "Add friends by their couch name" : "\(friends.friends.count) friend\(friends.friends.count == 1 ? "" : "s")" + (friends.incoming.isEmpty ? "" : " · \(friends.incoming.count) new"))
                                        .font(.footnote).foregroundStyle(Theme.dim)
                                }
                                Spacer()
                                Image(systemName: "chevron.right").font(.footnote.weight(.bold)).foregroundStyle(Theme.faint)
                            }
                            .padding(14)
                            .background(Theme.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .buttonStyle(PressScale())
                        .foregroundStyle(.white)
                        // can't agree on what to watch
                        PickTile()
                        // the scenes game, under your friends (when it's on)
                        if Router.shared.scenes { ScenesCard() }
                        // what's on the phone (once there's something)
                        if !Downloads.shared.items.isEmpty { DownloadsCard() }
                    } else {
                        ContentUnavailableView {
                            Label("Your couch is empty", systemImage: "sofa")
                        } description: {
                            Text("Sign in to add friends, see what they're watching and join them.")
                        } actions: {
                            Button("Sign in") { Router.shared.settings = true }.buttonStyle(.bordered)
                        }
                        .padding(.top, 40)
                    }
                }
                .padding(.horizontal, Theme.pad)
            }
            .padding(.vertical, 12)
        }
        .background(Theme.bg)
        .navigationTitle("My couch")
        .topFade()
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        // (again when your sign-in changes or settles: the crew's row doesn't stay empty because it was asked for too soon)
        .task(id: "\(account.personId ?? "")|\(account.crew)") {
            if people.isEmpty { people = crew.peopleBefore() }
            await crew.refresh()
            await friends.refresh()
            await crew.refreshTheatre()
            if account.crew, let p = await crew.people() { withAnimation(.snappy) { people = p } }
            // (what showed last time is on screen already: this only changes what's changed, in place)
            let s = await crew.said(), pp = await crew.past()
            withAnimation(.snappy) { said = s; past = pp }
            Remembered.set("said", Array(s.prefix(20)))
            Remembered.set("past", pp)
            // public lists: the crew's and your friends' (a dozen people at most)
            let who = Array(Set(people.map(\.id) + friends.friends.map(\.id))).prefix(12)
            var all: [SharedList] = []
            await withTaskGroup(of: [SharedList].self) { g in
                for id in who { g.addTask { await ListShare.of(id) } }
                for await l in g { all += l }
            }
            let sorted = all.sorted { $0.name < $1.name }
            withAnimation(.snappy) { shared = sorted }
            Remembered.set("shared", sorted)
        }
        .refreshable {
            await crew.refresh(force: true)
            await friends.refresh(force: true)
            await crew.refreshTheatre()
            if account.crew, let p = await crew.people() { people = p }
            said = await crew.said()
            past = await crew.past()
        }
    }
}

/// A get-together that happened: what you watched, and the faces that were there.
struct PastPartyCard: View {
    let party: PastParty

    var body: some View {
        NavigationLink(value: party.title) {
            VStack(alignment: .leading, spacing: 8) {
                ZStack(alignment: .bottomLeading) {
                    Color.clear.frame(width: 224, height: 124)
                        .overlay { CleanArt(meta: party.title) }
                        .clipped()
                        .footBlur(0.5, darken: 0.4)
                    SmallLogo(meta: party.title, maxWidth: 110, maxHeight: 32, onArt: true).padding(9)
                }
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                HStack(spacing: 8) {
                    // everyone who was there, shoulder to shoulder
                    HStack(spacing: -9) {
                        ForEach(party.people.prefix(6)) { p in
                            AsyncImage(url: p.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: {
                                Circle().fill(Color(white: 0.22)).overlay(Text(String(p.name.prefix(1)).uppercased()).font(.caption2.weight(.bold)))
                            }
                            .frame(width: 26, height: 26).clipShape(Circle())
                            .overlay(Circle().stroke(Theme.bg, lineWidth: 2))
                        }
                        if party.people.count > 6 {
                            Text("+\(party.people.count - 6)").font(.caption2.weight(.bold)).frame(width: 26, height: 26)
                                .background(Color(white: 0.2), in: Circle()).overlay(Circle().stroke(Theme.bg, lineWidth: 2))
                        }
                    }
                    Text(party.at.formatted(.relative(presentation: .named))).font(.caption).foregroundStyle(Theme.dim).lineLimit(1)
                }
            }
            .frame(width: 224, alignment: .leading)
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel("Watched \(party.title.name) with \(party.people.map(\.name).joined(separator: ", "))")
    }
}


/// My couch's way into the scenes game: guess the film from a blink of a scene.
struct ScenesCard: View {
    @State private var on = false
    var body: some View {
        NavigationLink(value: Page.game) {
            HStack(spacing: 14) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(LinearGradient(colors: [GameTint.gold, GameTint.gold.opacity(0.55)], startPoint: .topLeading, endPoint: .bottomTrailing))
                    Image(systemName: "film.stack.fill").font(.system(size: 22, weight: .bold)).foregroundStyle(.black.opacity(0.8))
                        .symbolEffect(.bounce, value: on)
                }
                .frame(width: 54, height: 54)
                VStack(alignment: .leading, spacing: 3) {
                    Text("Guess the scene").font(.headline)
                    Text("today's five scenes · beat your friends").font(.subheadline).foregroundStyle(Theme.dim)
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.footnote.weight(.bold)).foregroundStyle(Theme.faint)
            }
            .padding(14)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(GameTint.gold.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .onAppear { on.toggle() }
    }
}
