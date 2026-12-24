// My Lists: what you saved. One list at a time (pick it from the name at
// the top: My List, which holds everything, or one of your own), shown the
// way you like: as lines, a grid of posters, a honeycomb of bubbles that
// swell as they near the middle (like the Apple Watch's apps), or a deck
// of cards to flick through when you can't decide.

import SwiftUI
import TipKit

struct MyListsView: View {
    enum Look: String, CaseIterable {
        case lines, grid, bubbles, cards
        var symbol: String {
            switch self {
            case .lines: "list.bullet"
            case .grid: "square.grid.3x3.fill"
            case .bubbles: "circle.hexagongrid.fill"
            case .cards: "rectangle.stack.fill"
            }
        }
        var name: String {
            switch self {
            case .lines: "List"
            case .grid: "Grid"
            case .bubbles: "Bubbles"
            case .cards: "Cards"
            }
        }
    }

    @State private var lib = Library.shared
    @State private var coming = ComingUp.shared
    @State private var newList = false
    @State private var settings = false
    @State private var listName = ""
    @AppStorage("lists.look") private var lookRaw = Look.grid.rawValue
    /// "" = My List, else one of your own lists
    @AppStorage("lists.which") private var which = ""
    private var look: Look { Look(rawValue: lookRaw) ?? .grid }
    private let cols = [GridItem(.adaptive(minimum: 96, maximum: 160), spacing: 10)]

    private var own: CouchList? { lib.lists.first { $0.id == which } }
    private var items: [MetaPreview] { own?.items ?? lib.myList }
    private var name: String { own?.name ?? "My List" }

    var body: some View {
        VStack(spacing: 0) {
            if items.isEmpty {
                ContentUnavailableView(own == nil ? "Nothing saved yet" : "This list is empty", systemImage: "bookmark",
                                       description: Text(own == nil ? "Tap the bookmark on any title and it lands here." : "Fill it from any title's save button."))
                    .frame(maxHeight: .infinity)
            } else {
                switch look {
                case .lines: lines
                case .grid: grid
                case .bubbles: Bubbles(items: items)
                // (its layout doesn't move when the tab bar comes and goes: the pile stays put)
                case .cards: Deck(items: items).id(which).ignoresSafeArea(.container, edges: .bottom)
                }
            }
        }
        .background(Theme.bg)
        // (the tab bar steps away here: it sat on top of the lists)
        .onAppear { withAnimation(.snappy) { Router.shared.hush = true } }
        .onDisappear { withAnimation(.snappy) { Router.shared.hush = false } }
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        // which list, how to look at it and its settings all live in the bar (where nothing on the page can get in their way)
        .toolbar {
            ToolbarItem(placement: .principal) { listMenu }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Menu {
                    Picker("Show as", selection: Binding(get: { lookRaw }, set: { v in withAnimation(.snappy) { lookRaw = v } })) {
                        ForEach(Look.allCases, id: \.self) { Label($0.name, systemImage: $0.symbol).tag($0.rawValue) }
                    }
                } label: { Image(systemName: look.symbol) }
                .accessibilityLabel("Show as")
                Button { settings = true } label: { Image(systemName: "gearshape") }
                    .accessibilityLabel("List settings")
            }
        }
        .sensoryFeedback(.selection, trigger: lookRaw)
        .sheet(isPresented: $settings) {
            ListSettings(listId: which) { which = "" }
                .presentationDetents([.medium])
        }
        .task { await coming.refresh() }
        // (lists edited together: as they are now, and kept so while you look: what someone adds shows within a few seconds)
        .task(id: which) {
            await lib.refreshTogether()
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(4))
                guard let l = own, l.together, let now = await ListShare.get(l.id) else { continue }
                withAnimation(.snappy) { lib.take(now) }
            }
        }
        .onChange(of: lib.lists.map(\.id)) { _, ids in if !which.isEmpty, !ids.contains(which) { which = "" } }
        .alert("New list", isPresented: $newList) {
            TextField("Halloween, with dad…", text: $listName)
            Button("Create") {
                if let l = lib.newList(listName) {
                    which = l.id
                    HUD.show("text.badge.plus", "Made \"\(l.name)\"")
                }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    /// Which list: a menu on its name, in the middle of the bar.
    private var listMenu: some View {
        Menu {
            Picker("List", selection: $which) {
                Label("My List", systemImage: "bookmark.fill").tag("")
                ForEach(lib.lists) { l in Label(l.name, systemImage: l.shared ? "globe" : "list.bullet").tag(l.id) }
            }
            Divider()
            Button { listName = ""; newList = true } label: { Label("New list", systemImage: "plus") }
        } label: {
            HStack(spacing: 5) {
                Text(name).font(.headline).lineLimit(1)
                Text("\(items.count)").font(.footnote.weight(.semibold)).foregroundStyle(Theme.faint)
                Image(systemName: "chevron.down").font(.system(size: 10, weight: .bold)).foregroundStyle(Theme.dim)
            }
            .foregroundStyle(.white)
        }
        .accessibilityLabel("List: \(name)")
    }

    private func remove(_ m: MetaPreview) {
        withAnimation(.snappy) {
            if let own { lib.toggle(m, in: own) } else { lib.toggleList(m) }
        }
    }

    private var lines: some View {
        List {
            ForEach(items) { m in
                TitleLink(m) {
                    HStack(spacing: 12) {
                        Art(url: m.posterURL).frame(width: 46, height: 69).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                        VStack(alignment: .leading, spacing: 3) {
                            Text(m.name).font(.subheadline.weight(.semibold)).lineLimit(2)
                            Text(([m.type == .movie ? "Movie" : "Series", m.year].filter { !$0.isEmpty } + (m.genres ?? []).prefix(1)).joined(separator: " · "))
                                .font(.caption).foregroundStyle(Theme.dim).lineLimit(1)
                            if let p = lib.resume(m.id), !p.finished {
                                ProgressBar(value: p.fraction).frame(width: 90, height: 3).clipShape(Capsule())
                            }
                        }
                    }
                }
                .listRowBackground(Theme.bg)
                .swipeActions(edge: .trailing) { Button("Remove", role: .destructive) { remove(m) } }
                .contextMenu { TitleMenu(meta: m) }
            }
            if own == nil, !coming.items.isEmpty {
                ComingUpSection(items: coming.items).listRowInsets(EdgeInsets()).listRowBackground(Theme.bg).listRowSeparator(.hidden)
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
    }

    private var grid: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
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
                if own == nil, !coming.items.isEmpty { ComingUpSection(items: coming.items) }
            }
            .padding(.bottom, 20)
        }
        .refreshable {
            await coming.refresh(force: true)
            await Simkl.shared.sync(force: true)
        }
    }
}

/// The honeycomb, like the Apple Watch's apps: round posters packed in
/// offset rows that you push around with a finger. They swell toward the
/// middle of the screen and shrink and crowd in toward its edges, and the
/// sheet glides on after you let go. Endless (the switch, top right): it
/// wraps round in every direction, so there's no edge to reach.
private struct Bubbles: View {
    let items: [MetaPreview]
    @AppStorage("lists.bubbles.endless") private var endless = true
    @State private var at: CGSize = .zero
    @State private var from: CGSize = .zero
    @State private var glide: Task<Void, Never>?
    @State private var router = Router.shared
    private let size: CGFloat = 84
    // (a true honeycomb: neighbours touch, none sits on another)
    private var dx: CGFloat { size * 1.06 }
    private var dy: CGFloat { size * 0.92 }
    /// a finger is pushing the sheet (so letting go isn't a tap on whatever is under it)
    @State private var moving = false
    @State private var centre = ""

    /// columns in one turn of the sheet (as near to square as the count allows)
    private var per: Int { max(2, Int(Double(items.count).squareRoot().rounded(.up))) }
    private var rows: Int { max(1, Int((Double(items.count) / Double(per)).rounded(.up))) }

    private func item(_ c: Int, _ r: Int) -> MetaPreview? {
        guard !items.isEmpty else { return nil }
        if endless {
            let i = ((r % rows) + rows) % rows * per + ((c % per) + per) % per
            return items[i % items.count]
        }
        guard c >= 0, c < per, r >= 0, r < rows, r * per + c < items.count else { return nil }
        return items[r * per + c]
    }

    var body: some View {
        GeometryReader { g in
            let mid = CGPoint(x: g.size.width / 2, y: g.size.height / 2)
            let reach = hypot(g.size.width, g.size.height) / 2
            // which cells are near the screen right now
            let c0 = Int(((-at.width - mid.x) / dx).rounded(.down)) - 1
            let c1 = Int(((-at.width + mid.x) / dx).rounded(.up)) + 1
            let r0 = Int(((-at.height - mid.y) / dy).rounded(.down)) - 1
            let r1 = Int(((-at.height + mid.y) / dy).rounded(.up)) + 1
            ZStack {
                ForEach(Array(r0...r1), id: \.self) { r in
                    ForEach(Array(c0...c1), id: \.self) { c in
                        if let m = item(c, r) {
                            // where it sits on the flat sheet, measured from the middle of the screen
                            let fx: CGFloat = CGFloat(c) * dx + (r.isMultiple(of: 2) ? 0 : dx / 2) + at.width
                            let fy: CGFloat = CGFloat(r) * dy + at.height
                            bubble(m, fx: fx, fy: fy, reach: reach, mid: mid)
                        }
                    }
                }
            }
            .frame(width: g.size.width, height: g.size.height)
            .contentShape(Rectangle())
            .simultaneousGesture(
                DragGesture(minimumDistance: 6)
                    .onChanged { v in
                        glide?.cancel()
                        moving = true
                        at = hold(CGSize(width: from.width + v.translation.width, height: from.height + v.translation.height), g.size)
                    }
                    .onEnded { v in
                        from = at
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { moving = false }
                        // it glides on, slowing, the way a real thing would
                        var vx = (v.predictedEndTranslation.width - v.translation.width) * 4
                        var vy = (v.predictedEndTranslation.height - v.translation.height) * 4
                        glide?.cancel()
                        glide = Task { @MainActor in
                            var last = Date()
                            while !Task.isCancelled, abs(vx) + abs(vy) > 14 {
                                try? await Task.sleep(for: .milliseconds(16))
                                let now = Date()
                                let dt = min(0.05, now.timeIntervalSince(last))
                                last = now
                                at = hold(CGSize(width: at.width + vx * dt, height: at.height + vy * dt), g.size)
                                from = at
                                let slow = pow(0.05, dt)
                                vx *= slow
                                vy *= slow
                            }
                            if !Task.isCancelled { settle(g.size) }
                        }
                    }
            )
            .overlay(alignment: .topTrailing) {
                Toggle(isOn: $endless.animation(.snappy)) {
                    Image(systemName: "infinity").font(.system(size: 14, weight: .bold))
                }
                .toggleStyle(.switch)
                .tint(GameTint.green)
                .fixedSize()
                .padding(.horizontal, 12).frame(height: 40)
                .glass(Capsule())
                .padding(.trailing, Theme.pad).padding(.top, 4)
                .accessibilityLabel("Endless")
            }
            .onChange(of: at) { _, _ in
                let c = cell()
                if c != centre { centre = c }
            }
            .sensoryFeedback(.selection, trigger: centre)
            .onChange(of: endless) { _, _ in
                glide?.cancel()
                at = centred()
                from = at
            }
            .onAppear {
                at = centred()
                from = at
            }
            .clipped()
        }
    }

    /// One bubble, through the lens: big in the middle, smaller and drawn inward toward the edges.
    private func bubble(_ m: MetaPreview, fx: CGFloat, fy: CGFloat, reach: CGFloat, mid: CGPoint) -> some View {
        let d: CGFloat = min(1.25, hypot(fx, fy) / reach)
        // (the one in the middle stands out from its neighbours)
        let near: CGFloat = max(0, 1 - hypot(fx, fy) / (dx * 0.85))
        let scale: CGFloat = max(0.2, 1.0 - 0.8 * d * d) * (1 + 0.3 * near * near * (3 - 2 * near))
        let squeeze: CGFloat = 1 - 0.24 * d * d
        let fade: Double = Double(min(1, 0.25 + scale))
        return Art(url: m.posterURL, px: 320).frame(width: size, height: size).clipShape(Circle())
            .overlay(Circle().strokeBorder(.white.opacity(0.16), lineWidth: 1))
            .contentShape(Circle())
            // (a tap, not a button: a button fires when a drag ends on it)
            .onTapGesture { if !moving { router.open(m) } }
            .contextMenu { TitleMenu(meta: m) }
            .accessibilityLabel(m.name)
            .accessibilityAddTraits(.isButton)
            .scaleEffect(scale)
            .opacity(fade)
            .position(x: mid.x + fx * squeeze, y: mid.y + fy * squeeze)
            .zIndex(Double(scale))
    }

    /// which bubble is nearest the middle: "column,row"
    private func cell() -> String {
        let r = Int((-at.height / dy).rounded())
        let c = Int(((-at.width - (r.isMultiple(of: 2) ? 0 : dx / 2)) / dx).rounded())
        return "\(c),\(r)"
    }
    /// the sheet comes to rest with a bubble dead centre (a little snap)
    private func settle(_ screen: CGSize) {
        let r = (-at.height / dy).rounded()
        let off: CGFloat = Int(r).isMultiple(of: 2) ? 0 : dx / 2
        let c = ((-at.width - off) / dx).rounded()
        let to = hold(CGSize(width: -(c * dx + off), height: -r * dy), screen)
        withAnimation(.spring(duration: 0.38, bounce: 0.35)) { at = to }
        from = to
    }

    /// the middle of the sheet in the middle of the screen
    private func centred() -> CGSize {
        CGSize(width: -CGFloat(per - 1) * dx / 2, height: -CGFloat(rows - 1) * dy / 2)
    }
    /// with an edge (endless off): the sheet can't be pushed off the screen
    private func hold(_ p: CGSize, _ screen: CGSize) -> CGSize {
        guard !endless else { return p }
        let w = CGFloat(per - 1) * dx, h = CGFloat(rows - 1) * dy
        return CGSize(width: min(screen.width * 0.3, max(-w - screen.width * 0.3, p.width)), height: min(screen.height * 0.3, max(-h - screen.height * 0.3, p.height)))
    }
}

/// A deck to flick through: right to open the one on top, left for the next.
private struct Deck: View {
    let items: [MetaPreview]
    @State private var at = 0
    @State private var drag: CGSize = .zero
    @State private var router = Router.shared

    var body: some View {
        let n = items.count
        VStack(spacing: 18) {
            GeometryReader { g in
                let w = min(g.size.width - 64, (g.size.height - 10) * 2 / 3)
                ZStack {
                    // the next two underneath, then the one on top
                    // (each card is its title, so the one underneath simply becomes the top one: nothing is swapped in front)
                    let shown = Array((0..<min(3, n)).map { (k: $0, m: items[(at + $0) % n]) })
                    ForEach(shown, id: \.m.id) { card in
                        let k = card.k, m = card.m
                        let top = k == 0
                        Art(url: m.posterURL, px: 1000)
                            .frame(width: w, height: w * 1.5)
                            .clipShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
                            .contentShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(.white.opacity(0.12), lineWidth: 1))
                            .overlay(alignment: .top) {
                                if top, abs(drag.width) > 30 {
                                    Label(drag.width > 0 ? "Open" : "Next", systemImage: drag.width > 0 ? "play.fill" : "arrow.uturn.right")
                                        .font(.headline.weight(.heavy))
                                        .padding(.horizontal, 14).frame(height: 40)
                                        .background(drag.width > 0 ? GameTint.green : Color(white: 0.25), in: Capsule())
                                        .foregroundStyle(drag.width > 0 ? .black : .white)
                                        .padding(.top, 18)
                                        .opacity(min(1, Double(abs(drag.width)) / 110))
                                }
                            }
                            .shadow(color: .black.opacity(0.5), radius: 14, y: 8)
                            .scaleEffect(1 - CGFloat(k) * 0.05)
                            .offset(y: CGFloat(k) * 14)
                            .offset(top ? drag : .zero)
                            .rotationEffect(.degrees(top ? Double(drag.width) / 18 : 0))
                            .zIndex(Double(10 - k))
                            // (a card leaving has already flown off; one arriving slips in at the back)
                            .transition(.asymmetric(insertion: .opacity, removal: .identity))
                            .accessibilityLabel(m.name)
                    }
                }
                .frame(width: w + 40, height: w * 1.5 + 30)
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 12)
                        .onChanged { drag = $0.translation }
                        .onEnded { v in
                            if v.translation.width > 110 {
                                open()
                            } else if v.translation.width < -110 {
                                next()
                            } else {
                                withAnimation(.spring(response: 0.35, dampingFraction: 0.7)) { drag = .zero }
                            }
                        }
                )
                .onTapGesture { open() }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            // (the card in your hand passes over the words and the buttons under the pile)
            .zIndex(3)
            let m = items[at % n]
            VStack(spacing: 4) {
                Text(m.name).font(.headline).lineLimit(1)
                Text(([m.type == .movie ? "Movie" : "Series", m.year].filter { !$0.isEmpty } + (m.genres ?? []).prefix(2)).joined(separator: " · "))
                    .font(.footnote).foregroundStyle(Theme.dim).lineLimit(1)
            }
            .padding(.horizontal, Theme.pad)
            HStack(spacing: 26) {
                round("xmark", "Next") { next() }
                Button {
                    Task { if let d = try? await Cinemeta.shared.meta(m.type, m.id) { await Playback.shared.play(d) } }
                } label: {
                    Image(systemName: "play.fill").font(.system(size: 24, weight: .bold)).frame(width: 68, height: 68)
                        .background(.white, in: Circle()).foregroundStyle(.black)
                }
                .buttonStyle(PressScale())
                .accessibilityLabel("Play \(m.name)")
                round("info", "Details") { open() }
            }
            .padding(.bottom, 96)
        }
        .padding(.top, 6)
        .sensoryFeedback(.impact(weight: .light), trigger: at)
    }

    private func round(_ symbol: String, _ label: String, _ go: @escaping () -> Void) -> some View {
        Button(action: go) {
            Image(systemName: symbol).font(.system(size: 18, weight: .bold)).frame(width: 52, height: 52).glass(Circle())
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel(label)
    }

    private func next() {
        withAnimation(.easeIn(duration: 0.2)) { drag = CGSize(width: -520, height: 30) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
            // the card that flew off goes; the next one is already there and just comes forward
            var t = Transaction(animation: .spring(response: 0.35, dampingFraction: 0.8))
            t.disablesAnimations = false
            withTransaction(t) {
                at = (at + 1) % max(1, items.count)
                drag = .zero
            }
        }
    }
    private func open() {
        withAnimation(.spring(response: 0.35, dampingFraction: 0.7)) { drag = .zero }
        router.open(items[at % max(1, items.count)])
    }
}

/// One list's settings: who can see it, sending it to someone, its name, and deleting it.
struct ListSettings: View {
    /// "" = My List
    let listId: String
    /// the list was deleted
    var gone: () -> Void = {}
    @State private var lib = Library.shared
    @AppStorage("profile.listOpen") private var mineOpen = false
    @State private var busy = false
    @State private var renaming = false
    @State private var newName = ""
    @State private var error: String?
    @State private var invitation: URL?
    @Environment(\.dismiss) private var dismiss

    private var own: CouchList? { lib.lists.first { $0.id == listId } }
    private var isOpen: Bool { own?.shared ?? mineOpen }

    var body: some View {
        NavigationStack {
            Form {
                // (who can see it: yours to decide, not a list you were invited into)
                if own?.by == nil {
                Section {
                    Toggle(isOn: Binding(get: { isOpen }, set: { on in
                        busy = true
                        Task {
                            if let l = own {
                                error = await lib.setPublic(l, on)
                            } else {
                                mineOpen = on
                                if let now = await Crew.shared.publishList(open: on) { mineOpen = now } else { mineOpen = !on; error = "Sign in to show your list on your page." }
                            }
                            busy = false
                        }
                    })) {
                        Label("Public", systemImage: "globe")
                    }
                    .disabled(busy)
                } footer: {
                    Text(own == nil ? "Your friends see My List on your page." : "It shows on your page, and anyone with its link can see it and save a copy.")
                }
                }
                if let l = own, l.by == nil {
                    Section {
                        // someone you invite can add to it and take from it, the same as you
                        if let invitation {
                            ShareLink(item: invitation) { Label("Send the invitation", systemImage: "paperplane.fill") }
                        } else {
                            Button {
                                busy = true
                                Task {
                                    let (u, e) = await lib.invite(to: l)
                                    invitation = u; error = e; busy = false
                                }
                            } label: { Label("Invite someone to edit it with you", systemImage: "person.badge.plus") }
                            .disabled(busy)
                        }
                        Button { newName = l.name; renaming = true } label: { Label("Rename", systemImage: "pencil") }
                    } footer: {
                        Text(l.co == true ? "This list is edited together. Anyone you send the invitation to can join." : "Inviting someone makes the list public.")
                    }
                    Section {
                        Button(role: .destructive) {
                            lib.deleteList(l)
                            gone()
                            dismiss()
                        } label: { Label("Delete this list", systemImage: "trash") }
                    }
                } else if let l = own {
                    // someone else's list that you're on
                    Section {
                        Button(role: .destructive) {
                            Task { await ListShare.leave(l.id) }
                            lib.deleteList(l)
                            gone()
                            dismiss()
                        } label: { Label("Leave this list", systemImage: "rectangle.portrait.and.arrow.right") }
                    } header: {
                        Text("A list by \(l.by ?? "someone"), edited together")
                    }
                }
            }
            .navigationTitle(own?.name ?? "My List")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .alert("Rename", isPresented: $renaming) {
                TextField("Name", text: $newName)
                Button("Save") { if let l = own { lib.rename(l, newName) } }
                Button("Cancel", role: .cancel) {}
            }
            .alert("couldn't do that", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
                Button("OK", role: .cancel) {}
            } message: { Text(error ?? "") }
        }
    }
}
