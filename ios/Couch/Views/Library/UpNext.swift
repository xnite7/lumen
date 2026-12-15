// Up Next: a calendar of new episodes of the shows you watch and save, by day,
// from today on (and a few days back, for what just came out).

import SwiftUI

struct UpNextCard: View {
    var body: some View {
        NavigationLink(value: Page.upNext) {
            HStack(spacing: 14) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Color.white.opacity(0.1))
                    Image(systemName: "calendar").font(.system(size: 22, weight: .semibold))
                }
                .frame(width: 54, height: 54)
                VStack(alignment: .leading, spacing: 3) {
                    Text("Up Next").font(.headline)
                    Text("when new episodes of your shows come out").font(.subheadline).foregroundStyle(Theme.dim)
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.footnote.weight(.bold)).foregroundStyle(Theme.faint)
            }
            .padding(14)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
    }
}

struct UpNextView: View {
    struct Drop: Identifiable {
        let show: MetaPreview
        let ep: Episode
        let day: Date
        var id: String { ep.id }
    }
    @State private var days: [(day: Date, drops: [Drop])] = []
    @State private var loaded = false

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 22, pinnedViews: [.sectionHeaders]) {
                if loaded && days.isEmpty {
                    ContentUnavailableView("Nothing coming up", systemImage: "calendar",
                                           description: Text("Save a show or start watching one, and its new episodes show up here."))
                        .padding(.top, 60)
                }
                ForEach(days, id: \.day) { d in
                    Section {
                        ForEach(d.drops) { x in row(x) }
                    } header: {
                        Text(label(d.day))
                            .font(.rowTitle)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, Theme.pad).padding(.vertical, 8)
                            .background(Theme.bg.opacity(0.92))
                    }
                }
            }
            .padding(.bottom, 40)
        }
        .overlay { if !loaded { CouchLoader() } }
        .background(Theme.bg)
        .navigationTitle("Up Next")
        .task { if !loaded { await load() } }
    }

    private func row(_ x: Drop) -> some View {
        TitleLink(x.show) {
            HStack(spacing: 14) {
                Color.clear.frame(width: 120, height: 68)
                    .overlay { Art(url: x.ep.thumbnail.flatMap(URL.init(string:)), fallback: x.show.posterURL) }
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    Text(x.show.name).font(.subheadline.weight(.semibold)).lineLimit(1)
                    Text("S\(x.ep.season ?? 0) E\(x.ep.episode ?? 0) · \(x.ep.label)").font(.footnote).foregroundStyle(Theme.dim).lineLimit(2)
                }
                Spacer(minLength: 0)
                if x.day <= Date() { Text("OUT").font(.caption2.weight(.heavy)).padding(.horizontal, 6).padding(.vertical, 3).background(.white, in: Capsule()).foregroundStyle(.black) }
            }
            .padding(.horizontal, Theme.pad)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
    }

    private func label(_ d: Date) -> String {
        let c = Calendar.current
        if c.isDateInToday(d) { return "Today" }
        if c.isDateInTomorrow(d) { return "Tomorrow" }
        if c.isDateInYesterday(d) { return "Yesterday" }
        let f = DateFormatter()
        f.setLocalizedDateFormatFromTemplate(c.dateComponents([.day], from: .now, to: d).day.map { abs($0) < 7 } == true ? "EEEE" : "EEEE d MMM")
        return f.string(from: d)
    }

    /// your shows: saved, being watched, recently watched (a couple of dozen at most)
    private func load() async {
        let lib = Library.shared
        var seen = Set<String>()
        let shows = (lib.continueWatching.map(\.meta) + lib.myList + History.shared.recent(60).compactMap { h in
            h.type == .series ? MetaPreview(id: h.id, type: .series, name: h.name, poster: nil) : nil
        })
        .filter { $0.type == .series && $0.id.hasPrefix("tt") && seen.insert($0.id).inserted }
        .prefix(30)
        let iso = ISO8601DateFormatter()
        iso.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let plain = ISO8601DateFormatter()
        let from = Calendar.current.date(byAdding: .day, value: -3, to: Calendar.current.startOfDay(for: .now))!
        let until = Calendar.current.date(byAdding: .day, value: 60, to: .now)!
        var drops: [Drop] = []
        await withTaskGroup(of: [Drop].self) { g in
            for s in shows {
                g.addTask {
                    guard let d = try? await Cinemeta.shared.meta(.series, s.id) else { return [] }
                    return (d.videos ?? []).compactMap { e in
                        guard let r = e.released, let t = iso.date(from: r) ?? plain.date(from: r), t >= from, t <= until, (e.season ?? 0) > 0 else { return nil }
                        return Drop(show: s, ep: e, day: Calendar.current.startOfDay(for: t))
                    }
                }
            }
            for await x in g { drops += x }
        }
        let grouped = Dictionary(grouping: drops, by: \.day)
        days = grouped.keys.sorted().map { k in (k, grouped[k]!.sorted { ($0.show.name, $0.ep.episode ?? 0) < ($1.show.name, $1.ep.episode ?? 0) }) }
        loaded = true
    }
}
