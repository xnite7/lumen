// Your own page: who you are on the couch, your year in numbers, your
// friends, your month and your wrapped, and the lists you've made.

import SwiftUI

struct MyPage: View {
    @State private var account = Account.shared
    @State private var friends = Friends.shared
    @State private var lib = Library.shared
    @State private var history = History.shared
    @State private var naming = false
    @State private var month = false
    @State private var wrapped = false
    @State private var newList = false
    @State private var listName = ""

    private var year: Int { Calendar.current.component(.year, from: .now) }
    private var name: String { account.discord?.name ?? account.couch?.name ?? (friends.name.isEmpty ? "You" : friends.name) }

    var body: some View {
        let watched = history.year(year)
        let mins = watched.reduce(0) { n, w in n + (w.type == .movie ? (w.minutes ?? 110) : max(1, w.episodes ?? 1) * (w.minutes ?? 45)) }
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                // who you are
                HStack(spacing: 14) {
                    AsyncImage(url: account.discord?.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: {
                        Circle().fill(LinearGradient(colors: [GameTint.violet.opacity(0.7), GameTint.gold.opacity(0.6)], startPoint: .topLeading, endPoint: .bottomTrailing))
                            .overlay(Text(String(name.prefix(1)).uppercased()).font(.title.weight(.heavy)))
                    }
                    .frame(width: 76, height: 76).clipShape(Circle())
                    VStack(alignment: .leading, spacing: 4) {
                        Text(name).font(.title2.weight(.heavy)).lineLimit(1)
                        if account.isPerson {
                            Button { naming = true } label: {
                                Label(friends.handle.map { "@\($0)" } ?? "Pick your couch name", systemImage: friends.handle == nil ? "at" : "pencil")
                                    .font(.subheadline).foregroundStyle(Theme.dim)
                            }
                        } else {
                            Button { Router.shared.tab = .settings } label: {
                                Label("Sign in to add friends and share lists", systemImage: "person.crop.circle.badge.plus").font(.subheadline)
                            }
                        }
                        if account.pro { Label("couch Pro", systemImage: "checkmark.seal.fill").font(.caption.weight(.bold)).foregroundStyle(GameTint.gold) }
                    }
                    Spacer(minLength: 0)
                }

                // the year so far
                HStack(spacing: 10) {
                    tile("\(watched.count)", "titles in \(String(year))", GameTint.gold)
                    tile("~\(Int((Double(mins) / 60).rounded()))", "hours", GameTint.flame)
                    tile("\(lib.myList.count)", "on My List", GameTint.green)
                    tile("\(friends.friends.count)", friends.friends.count == 1 ? "friend" : "friends", GameTint.violet)
                }

                VStack(spacing: 10) {
                    if account.isPerson {
                        NavigationLink { FriendsView() } label: {
                            row("Friends", "person.2.fill", badge: friends.incoming.isEmpty ? nil : "\(friends.incoming.count) new")
                        }
                        .buttonStyle(PressScale())
                    }
                    Button { if account.pro { month = true } else { Router.shared.paywall = true } } label: { row("Your month", "calendar", locked: !account.pro) }
                        .buttonStyle(PressScale())
                    Button { if account.pro { wrapped = true } else { Router.shared.paywall = true } } label: {
                        row("Your \(String(year)) wrapped", "sparkles", locked: !account.pro, glow: true)
                    }
                    .buttonStyle(PressScale())
                }

                // your lists
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Text("Your lists").font(.rowTitle)
                        Spacer()
                        Button { listName = ""; newList = true } label: { Label("New", systemImage: "plus").font(.subheadline.weight(.semibold)) }
                    }
                    if lib.lists.isEmpty {
                        Text("Make a list (\"Halloween\", \"with dad\"), fill it from any title's long-press menu, and make it public to share it.")
                            .font(.footnote).foregroundStyle(Theme.dim)
                    }
                    ForEach(lib.lists) { l in
                        NavigationLink { ListPage(listId: l.id) } label: { ListCard(name: l.name, items: l.items, shared: l.shared) }
                            .buttonStyle(PressScale())
                    }
                }
            }
            .padding(Theme.pad)
            .padding(.bottom, 20)
            .frame(maxWidth: 760)
            .frame(maxWidth: .infinity)
        }
        .background(Theme.bg)
        .navigationTitle("Me")
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task { await friends.refresh() }
        .sheet(isPresented: $naming) { NameSheet().task { await friends.refresh(force: true) } }
        .navigationDestination(isPresented: $month) { MonthView() }
        .fullScreenCover(isPresented: $wrapped) { WrappedView() }
        .alert("New list", isPresented: $newList) {
            TextField("Halloween, with dad…", text: $listName)
            Button("Create") { if let l = lib.newList(listName) { HUD.show("text.badge.plus", "Made \"\(l.name)\"") } }
            Button("Cancel", role: .cancel) {}
        }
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
