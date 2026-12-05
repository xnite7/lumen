// Your own lists: a card with its posters fanned out, a page that shows it
// as a grid or as rows, and making it public (a link anyone can open, and
// it shows on your page).

import SwiftUI

struct SharedListRef: Identifiable { let id: String }

struct SharedList: Identifiable, Hashable, Codable {
    var id: String
    var name: String
    var owner: String
    var items: [MetaPreview]
}

/// Lists on the couch server (only the ones made public).
enum ListShare {
    private static func call(_ method: String, _ path: String, _ body: [String: Any]? = nil) async -> (Int, [String: Any]) {
        guard let tok = await Account.shared.token(guest: true) else { return (0, [:]) }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.timeoutInterval = 12
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, res) = try? await Net.session.data(for: r), let h = res as? HTTPURLResponse else { return (0, [:]) }
        return (h.statusCode, ((try? JSONSerialization.jsonObject(with: d)) as? [String: Any]) ?? [:])
    }

    private static func parse(_ v: [String: Any]) -> SharedList? {
        guard let id = v["id"] as? String, let name = v["name"] as? String else { return nil }
        let items = ((v["items"] as? [[String: Any]]) ?? []).compactMap { x -> MetaPreview? in
            guard let i = x["id"] as? String, let n = x["name"] as? String else { return nil }
            return MetaPreview(id: i, type: Kind(rawValue: x["type"] as? String ?? "movie") ?? .movie, name: n,
                               poster: (x["poster"] as? String).flatMap { $0.hasPrefix("http") ? $0 : nil })
        }
        return SharedList(id: id, name: name, owner: v["ownerName"] as? String ?? "someone", items: items)
    }

    /// Returns what went wrong, or nil.
    @MainActor static func put(_ l: CouchList) async -> String? {
        guard Account.shared.isPerson else { return "Sign in first (Settings) to make a list public." }
        let items = l.items.map { ["id": $0.id, "type": $0.type.rawValue, "name": $0.name, "poster": $0.poster ?? ""] }
        let (code, v) = await call("PUT", "/v1/me/lists/\(l.id)", ["name": l.name, "items": items])
        return code == 200 ? nil : (v["error"] as? String ?? (code == 0 ? "couldn't reach the couch server" : "couldn't share it"))
    }
    static func remove(_ id: String) async { _ = await call("DELETE", "/v1/me/lists/\(id)") }

    static func get(_ id: String) async -> SharedList? {
        let (code, v) = await call("GET", "/v1/me/lists/\(id)")
        return code == 200 ? (v["list"] as? [String: Any]).flatMap(parse) : nil
    }
    /// the lists you edit with others (someone else's)
    static func co() async -> [SharedList] {
        let (code, v) = await call("GET", "/v1/me/lists/co")
        return code == 200 ? ((v["lists"] as? [[String: Any]]) ?? []).compactMap(parse) : []
    }
    /// the word that lets someone onto a list of yours
    static func invite(_ id: String) async -> String? {
        let (code, v) = await call("POST", "/v1/me/lists/\(id)/invite", [:])
        return code == 200 ? v["code"] as? String : nil
    }
    static func join(_ id: String, code: String) async -> (SharedList?, String?) {
        let (status, v) = await call("POST", "/v1/me/lists/\(id)/join", ["code": code])
        return status == 200 ? ((v["list"] as? [String: Any]).flatMap(parse), nil) : (nil, v["error"] as? String)
    }
    static func leave(_ id: String) async { _ = await call("POST", "/v1/me/lists/\(id)/leave", [:]) }
    /// add to / take from a list edited together; gives back the list as it is now
    static func edit(_ id: String, add: [MetaPreview], remove: [String]) async -> SharedList? {
        let items = add.map { ["id": $0.id, "type": $0.type.rawValue, "name": $0.name, "poster": $0.poster ?? ""] }
        let (code, v) = await call("POST", "/v1/me/lists/\(id)/edit", ["add": items, "remove": remove])
        return code == 200 ? (v["list"] as? [String: Any]).flatMap(parse) : nil
    }
    static func of(_ person: String) async -> [SharedList] {
        let (code, v) = await call("GET", "/v1/me/lists/of/\(person)")
        return code == 200 ? ((v["lists"] as? [[String: Any]]) ?? []).compactMap(parse) : []
    }
}

/// A list as one wide button: its first posters fanned out, its name, how many.
struct ListCard: View {
    let name: String
    let items: [MetaPreview]
    var shared = false

    var body: some View {
        HStack(spacing: 14) {
            ZStack(alignment: .leading) {
                if items.isEmpty {
                    RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Color(white: 0.18)).frame(width: 46, height: 69)
                        .overlay(Image(systemName: "plus").foregroundStyle(Theme.faint))
                }
                ForEach(Array(items.prefix(4).enumerated().reversed()), id: \.element.id) { i, m in
                    Art(url: m.posterURL)
                        .frame(width: 46, height: 69)
                        .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(.black.opacity(0.55), lineWidth: 1.5))
                        .offset(x: CGFloat(i) * 26)
                        .shadow(color: .black.opacity(0.35), radius: 3, x: 2)
                }
            }
            .frame(width: 46 + CGFloat(max(0, min(items.count, 4) - 1)) * 26, height: 69, alignment: .leading)
            VStack(alignment: .leading, spacing: 3) {
                Text(name).font(.headline).lineLimit(1)
                HStack(spacing: 6) {
                    Text("\(items.count) title\(items.count == 1 ? "" : "s")")
                    if shared { Label("Public", systemImage: "globe").labelStyle(.titleAndIcon) }
                }
                .font(.footnote).foregroundStyle(Theme.dim)
            }
            Spacer(minLength: 4)
            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Theme.faint)
        }
        .padding(12)
        .foregroundStyle(.white)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

/// How a list is laid out (remembered).
enum ListLayout: String, CaseIterable {
    case grid, rows
    var symbol: String { self == .grid ? "square.grid.2x2" : "list.bullet" }
    var label: String { self == .grid ? "Grid" : "List" }
}

struct ListItems: View {
    let items: [MetaPreview]
    let layout: ListLayout
    var remove: ((MetaPreview) -> Void)?
    private let cols = [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)]

    var body: some View {
        if layout == .grid {
            LazyVGrid(columns: cols, spacing: 12) {
                ForEach(items) { m in
                    NavigationLink(value: m) {
                        Art(url: m.posterURL).aspectRatio(2 / 3, contentMode: .fill)
                            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                    }
                    .buttonStyle(PressScale())
                    .contextMenu {
                        TitleMenu(meta: m)
                        if let remove { Button("Remove from this list", systemImage: "minus.circle", role: .destructive) { remove(m) } }
                    }
                }
            }
        } else {
            LazyVStack(spacing: 8) {
                ForEach(items) { m in
                    NavigationLink(value: m) {
                        HStack(spacing: 12) {
                            Art(url: m.posterURL).frame(width: 50, height: 75).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                            VStack(alignment: .leading, spacing: 3) {
                                Text(m.name).font(.subheadline.weight(.semibold)).lineLimit(2).multilineTextAlignment(.leading)
                                Text([m.type == .series ? "Series" : "Film", m.year].filter { !$0.isEmpty }.joined(separator: " · "))
                                    .font(.caption).foregroundStyle(Theme.dim)
                            }
                            Spacer(minLength: 4)
                            if Library.shared.isWatched(m.id) { Image(systemName: "checkmark.circle.fill").foregroundStyle(GameTint.green) }
                        }
                        .padding(8)
                        .background(Theme.card, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .buttonStyle(PressScale())
                    .foregroundStyle(.white)
                    .contextMenu {
                        TitleMenu(meta: m)
                        if let remove { Button("Remove from this list", systemImage: "minus.circle", role: .destructive) { remove(m) } }
                    }
                }
            }
        }
    }
}

/// One of your lists.
struct ListPage: View {
    let listId: String
    @State private var lib = Library.shared
    @AppStorage("list.layout") private var layoutRaw = ListLayout.grid.rawValue
    @State private var renaming = false
    @State private var newName = ""
    @State private var busy = false
    @State private var error: String?
    @Environment(\.dismiss) private var dismiss

    private var list: CouchList? { lib.lists.first { $0.id == listId } }
    private var layout: ListLayout { ListLayout(rawValue: layoutRaw) ?? .grid }

    var body: some View {
        ScrollView {
            if let l = list {
                VStack(alignment: .leading, spacing: 16) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(l.name).font(.largeTitle.weight(.heavy))
                        HStack(spacing: 8) {
                            Text("\(l.items.count) title\(l.items.count == 1 ? "" : "s")")
                            Label(l.shared ? "Public" : "Private", systemImage: l.shared ? "globe" : "lock.fill").labelStyle(.titleAndIcon)
                        }
                        .font(.subheadline).foregroundStyle(Theme.dim)
                    }
                    if l.shared {
                        ShareLink(item: l.link) { Label("Share the link", systemImage: "square.and.arrow.up") }
                            .buttonStyle(PillButton(primary: false))
                    }
                    if l.items.isEmpty {
                        ContentUnavailableView("Nothing in it yet", systemImage: "text.badge.plus", description: Text("Long-press any title and choose Add to a list."))
                            .padding(.top, 30)
                    } else {
                        ListItems(items: l.items, layout: layout) { m in
                            lib.toggle(m, in: l)
                            HUD.show("minus.circle", "Removed \(m.name) from \(l.name)")
                        }
                    }
                }
                .padding(Theme.pad)
            }
        }
        .background(Theme.bg)
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Picker("Show as", selection: $layoutRaw) {
                        ForEach(ListLayout.allCases, id: \.rawValue) { Label($0.label, systemImage: $0.symbol).tag($0.rawValue) }
                    }
                    if let l = list {
                        Button(l.shared ? "Make private" : "Make public", systemImage: l.shared ? "lock" : "globe") {
                            busy = true
                            Task {
                                error = await lib.setPublic(l, !l.shared)
                                busy = false
                                if error == nil { HUD.show(l.shared ? "lock.fill" : "globe", l.shared ? "\(l.name) is private" : "\(l.name) is public") }
                            }
                        }
                        .disabled(busy)
                        Button("Rename", systemImage: "pencil") { newName = l.name; renaming = true }
                        Button("Delete this list", systemImage: "trash", role: .destructive) {
                            lib.deleteList(l)
                            dismiss()
                        }
                    }
                } label: { Image(systemName: "ellipsis.circle") }
                .accessibilityLabel("List options")
            }
        }
        .alert("Rename", isPresented: $renaming) {
            TextField("Name", text: $newName)
            Button("Save") { if let l = list { lib.rename(l, newName) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert("couldn't do that", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }
}

/// Someone's public list (from a link, or from their page).
struct SharedListView: View {
    let id: String
    @State private var list: SharedList?
    @State private var failed = false
    @AppStorage("list.layout") private var layoutRaw = ListLayout.grid.rawValue

    var body: some View {
        ScrollView {
            if let l = list {
                VStack(alignment: .leading, spacing: 16) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(l.name).font(.largeTitle.weight(.heavy))
                        Text("a list by \(l.owner) · \(l.items.count) title\(l.items.count == 1 ? "" : "s")").font(.subheadline).foregroundStyle(Theme.dim)
                    }
                    Button {
                        Library.shared.adopt(name: l.name, items: l.items)
                        HUD.show("square.and.arrow.down", "Saved a copy of \(l.name)")
                    } label: { Label("Save a copy to my lists", systemImage: "square.and.arrow.down") }
                        .buttonStyle(PillButton(primary: false))
                    ListItems(items: l.items, layout: ListLayout(rawValue: layoutRaw) ?? .grid)
                }
                .padding(Theme.pad)
            } else if failed {
                ContentUnavailableView("This list isn't public", systemImage: "lock", description: Text("Its owner made it private, or took it down."))
                    .padding(.top, 60)
            } else {
                CouchLoader().padding(.top, 60).frame(maxWidth: .infinity)
            }
        }
        .background(Theme.bg)
        .navigationBarTitleDisplayMode(.inline)
        .task {
            list = await ListShare.get(id)
            failed = list == nil
        }
    }
}
