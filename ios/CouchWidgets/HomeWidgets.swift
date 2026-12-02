// The home-screen widget (couch Pro). One widget; what it shows is picked
// by editing it (hold the widget → Edit Widget), the way Mail's picks a
// mailbox: Continue Watching, My List, Trending, or the next watch party.
// A list moves on to its next title every couple of minutes, sliding over.
// The app writes a snapshot into the App Group (WidgetSnapshot) and asks
// WidgetKit to reload; this only reads it.

import AppIntents
import SwiftUI
import WidgetKit

@main
struct CouchWidgetBundle: WidgetBundle {
    var body: some Widget {
        CouchWidget()
        ContinueControl()
        RemoteControl()
        NowPlayingActivity()
        PartyCountdownActivity()
    }
}

enum WidgetSource: String, AppEnum {
    case continueWatching, myList, trending, party

    static var typeDisplayRepresentation: TypeDisplayRepresentation = "What to show"
    static var caseDisplayRepresentations: [WidgetSource: DisplayRepresentation] = [
        .continueWatching: "Continue Watching",
        .myList: "My List",
        .trending: "Trending",
        .party: "Next watch party",
    ]
    /// the words at the top left of the widget
    var label: String {
        switch self {
        case .continueWatching: "CONTINUE"
        case .myList: "MY LIST"
        case .trending: "TRENDING"
        case .party: "WATCH PARTY"
        }
    }
}

struct PickSource: WidgetConfigurationIntent {
    static var title: LocalizedStringResource = "couch"
    static var description = IntentDescription("Choose what this widget shows.")

    @Parameter(title: "Show", default: .continueWatching)
    var source: WidgetSource
}

struct SnapshotEntry: TimelineEntry {
    let date: Date
    let snap: WidgetSnapshot
    var source: WidgetSource = .continueWatching
    /// which title leads (a list widget moves on through its titles)
    var lead = 0
}

struct SnapshotProvider: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> SnapshotEntry {
        SnapshotEntry(date: .now, snap: WidgetSnapshot(pro: true, continueWatching: [
            WidgetItem(id: "tt0110912", type: "movie", title: "Pulp Fiction", subtitle: "1994", progress: 0.4, imageFile: nil),
        ], myList: [], updated: .now))
    }
    func snapshot(for configuration: PickSource, in context: Context) async -> SnapshotEntry {
        if context.isPreview {
            // (in the widget gallery: your own titles when there are some)
            let real = WidgetSnapshot.load()
            return real.continueWatching.isEmpty ? placeholder(in: context) : SnapshotEntry(date: .now, snap: real, source: configuration.source)
        }
        return SnapshotEntry(date: .now, snap: .load(), source: configuration.source)
    }
    func timeline(for configuration: PickSource, in context: Context) async -> Timeline<SnapshotEntry> {
        let snap = WidgetSnapshot.load()
        let src = configuration.source
        let n = items(snap, src).count
        // one title: nothing to move on to. More: the next one every two minutes, for
        // two hours, then a new timeline (the app also reloads it whenever something changes)
        guard n > 1, snap.pro, src != .party else {
            return Timeline(entries: [SnapshotEntry(date: .now, snap: snap, source: src)], policy: .after(.now.addingTimeInterval(1800)))
        }
        let start = Date()
        let entries = (0..<60).map { i in SnapshotEntry(date: start.addingTimeInterval(Double(i) * 120), snap: snap, source: src, lead: i % n) }
        return Timeline(entries: entries, policy: .atEnd)
    }
}

func items(_ s: WidgetSnapshot, _ src: WidgetSource) -> [WidgetItem] {
    switch src {
    case .continueWatching: s.continueWatching
    case .myList: s.myList
    case .trending: s.trending ?? []
    case .party: []
    }
}

private func picture(_ file: String?) -> UIImage? {
    guard let file else { return nil }
    return UIImage(contentsOfFile: Shared.folder.appendingPathComponent(file).path)
}

private func image(_ item: WidgetItem) -> UIImage? { picture(item.imageFile) }

private func link(_ item: WidgetItem) -> URL {
    URL(string: "couch://title/\(item.type)/\(item.id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? item.id)")!
}

/// A title's picture, edge to edge, with its name and how far in you are
/// along the foot. `hero`: the big one (larger type, a play mark).
struct Card: View {
    let item: WidgetItem
    var hero = false
    /// the big card's buttons: Play, and (when it isn't your own list) add to My List
    var canSave = false
    var saved = false

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            Color(white: 0.1)
            if let ui = image(item) {
                // (the overlay keeps a wide picture from widening the card)
                Color.clear.overlay { Image(uiImage: ui).resizable().scaledToFill() }.clipped()
            }
            LinearGradient(stops: [.init(color: .clear, location: 0.35), .init(color: .black.opacity(0.55), location: 0.7), .init(color: .black.opacity(0.9), location: 1)],
                           startPoint: .top, endPoint: .bottom)
            VStack(alignment: .leading, spacing: hero ? 4 : 2) {
                Text(item.title)
                    .font(hero ? .subheadline.weight(.bold) : .caption.weight(.semibold))
                    .lineLimit(hero ? 2 : 1)
                    .minimumScaleFactor(0.85)
                if !item.subtitle.isEmpty {
                    Text(item.subtitle).font(.caption2).foregroundStyle(.white.opacity(0.72)).lineLimit(1)
                }
                if item.progress > 0 {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Capsule().fill(.white.opacity(0.28))
                            Capsule().fill(.white).frame(width: max(3, g.size.width * min(1, item.progress)))
                        }
                    }
                    .frame(height: 3)
                    .padding(.top, 2)
                }
            }
            .padding(hero ? 12 : 9)
            .padding(.trailing, hero ? (canSave ? 76 : 40) : 0)
            if hero {
                HStack(spacing: 8) {
                    if canSave {
                        Button(intent: SaveFromWidgetIntent(id: item.id, kind: item.type, name: item.title)) {
                            Image(systemName: saved ? "checkmark" : "plus").font(.system(size: 13, weight: .bold))
                                .frame(width: 30, height: 30).background(.white.opacity(0.22), in: Circle())
                        }
                        .accessibilityLabel(saved ? "On My List" : "Add to My List")
                    }
                    Button(intent: PlayFromWidgetIntent(id: item.id, kind: item.type)) {
                        Image(systemName: "play.fill").font(.system(size: 12, weight: .bold))
                            .frame(width: 30, height: 30).background(.white, in: Circle()).foregroundStyle(.black)
                    }
                    .accessibilityLabel("Play \(item.title)")
                }
                .buttonStyle(.plain)
                .padding(10)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
            }
        }
        .foregroundStyle(.white)
    }
}

/// A line in the big widget: a small picture, the name, how far in.
struct RowCard: View {
    let item: WidgetItem

    var body: some View {
        HStack(spacing: 10) {
            ZStack {
                Color(white: 0.14)
                if let ui = image(item) { Color.clear.overlay { Image(uiImage: ui).resizable().scaledToFill() }.clipped() }
            }
            .frame(width: 84, height: 48)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(item.title).font(.caption.weight(.semibold)).lineLimit(1)
                if !item.subtitle.isEmpty { Text(item.subtitle).font(.caption2).foregroundStyle(.white.opacity(0.65)).lineLimit(1) }
                if item.progress > 0 {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Capsule().fill(.white.opacity(0.22))
                            Capsule().fill(.white).frame(width: max(3, g.size.width * min(1, item.progress)))
                        }
                    }
                    .frame(height: 3)
                }
            }
            Spacer(minLength: 0)
        }
        .foregroundStyle(.white)
    }
}

struct Locked: View {
    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: "sparkles").font(.title3)
            Text("couch Pro").font(.headline)
            Text("unlock widgets in the app").font(.caption2).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .foregroundStyle(.white)
        .widgetURL(URL(string: "couch://pro"))
    }
}

struct Empty: View {
    let text: String
    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: "sofa.fill").font(.title).foregroundStyle(.white)
            Text(text).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
    }
}

/// Along the top of every widget: what it's showing on the left, couch's mark on the right.
struct Header: View {
    let label: String
    var body: some View {
        HStack(alignment: .center) {
            Text(label)
                .font(.system(size: 10, weight: .heavy))
                .kerning(0.8)
                .foregroundStyle(.white.opacity(0.92))
                .shadow(color: .black.opacity(0.7), radius: 3)
            Spacer(minLength: 4)
            // couch's mark, on its own, with a soft shade behind so it reads on any picture
            Image("Mark").resizable().scaledToFit()
                .foregroundStyle(.white)
                .frame(width: 26, height: 26)
                .background {
                    RadialGradient(colors: [.black.opacity(0.55), .black.opacity(0.25), .clear], center: .center, startRadius: 2, endRadius: 30)
                        .frame(width: 64, height: 64)
                        .blur(radius: 6)
                }
        }
        .padding(.horizontal, 11)
        .padding(.top, 10)
        // (a soft shade so the words read over a bright picture)
        .background(alignment: .top) {
            LinearGradient(colors: [.black.opacity(0.5), .clear], startPoint: .top, endPoint: .bottom).frame(height: 54).allowsHitTesting(false)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .allowsHitTesting(false)
    }
}

/// The next watch party: the title, who's hosting, and a clock counting down to it.
struct PartyView: View {
    let party: WidgetParty
    @Environment(\.widgetFamily) var family

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            Color(white: 0.1)
            if let ui = picture(party.imageFile) { Color.clear.overlay { Image(uiImage: ui).resizable().scaledToFill() }.clipped() }
            LinearGradient(stops: [.init(color: .clear, location: 0.25), .init(color: .black.opacity(0.6), location: 0.62), .init(color: .black.opacity(0.92), location: 1)],
                           startPoint: .top, endPoint: .bottom)
            VStack(alignment: .leading, spacing: 3) {
                if party.at > .now {
                    // (the system keeps this ticking by itself)
                    Text(party.at, style: .timer)
                        .font(.system(size: family == .systemSmall ? 22 : 28, weight: .bold, design: .rounded))
                        .monospacedDigit()
                        .lineLimit(1)
                        .minimumScaleFactor(0.6)
                } else {
                    Text("On now").font(.system(size: family == .systemSmall ? 20 : 26, weight: .bold, design: .rounded))
                }
                Text(party.title).font(.caption.weight(.semibold)).lineLimit(1)
                Text("\(party.at.formatted(.dateTime.weekday(.abbreviated).hour().minute())) · \(party.host)" + (party.going > 1 ? " · \(party.going) in" : ""))
                    .font(.caption2).foregroundStyle(.white.opacity(0.72)).lineLimit(1)
            }
            .padding(12)
        }
        .foregroundStyle(.white)
        .widgetURL(URL(string: "couch://title/\(party.type)/\(party.metaId)"))
    }
}

struct ListWidgetView: View {
    let entry: SnapshotEntry
    @Environment(\.widgetFamily) var family

    private var emptyText: String {
        switch entry.source {
        case .continueWatching: "start something and it shows up here"
        case .myList: "add titles to My List"
        case .trending: "open couch to load what's trending"
        case .party: "no watch party planned"
        }
    }

    var body: some View {
        switch family {
        case .accessoryRectangular, .accessoryCircular, .accessoryInline: lock
        default: home
        }
    }

    /// On the Lock Screen (and beside the clock): the title that leads, small.
    @ViewBuilder private var lock: some View {
        let all = items(entry.snap, entry.source)
        let first = all.isEmpty ? nil : all[entry.lead % all.count]
        let name = entry.source == .party ? (entry.snap.party?.title ?? "No watch party") : (first?.title ?? "couch")
        Group {
            switch family {
            case .accessoryInline:
                Label(name, systemImage: entry.source == .party ? "party.popper.fill" : "play.fill")
            case .accessoryCircular:
                if let f = first, f.progress > 0 {
                    Gauge(value: min(1, f.progress)) { Image(systemName: "play.fill") }.gaugeStyle(.accessoryCircularCapacity)
                } else {
                    ZStack {
                        AccessoryWidgetBackground()
                        Image("Mark").resizable().scaledToFit().padding(11)
                    }
                }
            default:
                VStack(alignment: .leading, spacing: 1) {
                    Text(entry.source.label).font(.system(size: 10, weight: .heavy)).kerning(0.6).opacity(0.7)
                    Text(name).font(.headline).lineLimit(1)
                    if entry.source == .party, let p = entry.snap.party {
                        Text(p.at, style: .relative).font(.caption).lineLimit(1)
                    } else if let f = first {
                        if f.progress > 0 { ProgressView(value: min(1, f.progress)).tint(.white) } else { Text(f.subtitle).font(.caption).opacity(0.8).lineLimit(1) }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .widgetURL(entry.source == .party ? URL(string: "couch://tab/home") : first.map(link))
        .containerBackground(for: .widget) { Color.clear }
    }

    @ViewBuilder private var home: some View {
        // from the title that leads now, round to the start again
        let all = items(entry.snap, entry.source)
        let list = all.isEmpty ? [] : Array((all + all)[(entry.lead % all.count)..<(entry.lead % all.count + all.count)])
        ZStack {
            if !entry.snap.pro {
                Locked()
            } else if entry.source == .party {
                if let p = entry.snap.party { PartyView(party: p) } else { Empty(text: emptyText) }
            } else if list.isEmpty {
                Empty(text: emptyText)
            } else {
                Group {
                    switch family {
                    case .systemSmall:
                        // one title, edge to edge
                        Card(item: list[0], hero: true, canSave: entry.source == .trending, saved: entry.snap.saved?.contains(list[0].id) ?? false).widgetURL(link(list[0]))
                    case .systemMedium:
                        // one big, the next beside it
                        HStack(spacing: 0) {
                            Link(destination: link(list[0])) { Card(item: list[0], hero: true, canSave: entry.source == .trending, saved: entry.snap.saved?.contains(list[0].id) ?? false) }
                            if list.count > 1 {
                                Link(destination: link(list[1])) { Card(item: list[1]) }
                                    .frame(width: 124)
                                    .overlay(alignment: .leading) { Rectangle().fill(.black).frame(width: 2) }
                            }
                        }
                    default:
                        // one across the top, the next ones as lines
                        VStack(spacing: 0) {
                            Link(destination: link(list[0])) { Card(item: list[0], hero: true, canSave: entry.source == .trending, saved: entry.snap.saved?.contains(list[0].id) ?? false) }
                            if list.count > 1 {
                                VStack(spacing: 10) {
                                    ForEach(list.dropFirst().prefix(2)) { i in Link(destination: link(i)) { RowCard(item: i) } }
                                }
                                .padding(12)
                            }
                        }
                    }
                }
                // (moving on to the next title: it slides in from the right)
                .id(list[0].id)
                .transition(.push(from: .trailing))
            }
            if entry.snap.pro { Header(label: entry.source.label) }
        }
        .containerBackground(for: .widget) { Color.black }
    }
}

struct CouchWidget: Widget {
    var body: some WidgetConfiguration {
        // (kind "continue": the Continue Watching widgets already on a Home Screen carry on as this one)
        AppIntentConfiguration(kind: "continue", intent: PickSource.self, provider: SnapshotProvider()) { e in
            ListWidgetView(entry: e)
        }
        .configurationDisplayName("couch")
        .description("Continue Watching, My List, Trending or the next watch party. Hold the widget and choose Edit Widget to pick.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .accessoryRectangular, .accessoryCircular, .accessoryInline])
        .contentMarginsDisabled()
    }
}

// MARK: Control Center, the Lock Screen and the Action button

/// A button that carries on with what you were watching.
struct ContinueControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "com.midnite.couch.continue") {
            ControlWidgetButton(action: ContinueWatchingIntent()) {
                Label("Continue Watching", systemImage: "play.fill")
            }
        }
        .displayName("Continue Watching")
        .description("Carry on with what you were last watching on couch.")
    }
}

/// A button for what your PC or Mac is playing: play or pause it from here.
struct RemoteControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "com.midnite.couch.remote") {
            ControlWidgetButton(action: RemotePlayPauseIntent()) {
                Label("Play / Pause Computer", systemImage: "playpause.fill")
            }
        }
        .displayName("Play / Pause on Computer")
        .description("Play or pause what couch is playing on your PC or Mac.")
    }
}
