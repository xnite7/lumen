// Home-screen widgets (couch Pro): Continue Watching and My List. The app
// writes a snapshot into the App Group (WidgetSnapshot) and asks WidgetKit
// to reload; these only read it.

import SwiftUI
import WidgetKit

@main
struct CouchWidgetBundle: WidgetBundle {
    var body: some Widget {
        ContinueWidget()
        MyListWidget()
        NowPlayingActivity()
    }
}

struct SnapshotEntry: TimelineEntry {
    let date: Date
    let snap: WidgetSnapshot
}

struct SnapshotProvider: TimelineProvider {
    func placeholder(in context: Context) -> SnapshotEntry {
        SnapshotEntry(date: .now, snap: WidgetSnapshot(pro: true, continueWatching: [
            WidgetItem(id: "tt0110912", type: "movie", title: "Pulp Fiction", subtitle: "1994", progress: 0.4, imageFile: nil),
        ], myList: [], updated: .now))
    }
    func getSnapshot(in context: Context, completion: @escaping (SnapshotEntry) -> Void) {
        completion(context.isPreview ? placeholder(in: context) : SnapshotEntry(date: .now, snap: .load()))
    }
    func getTimeline(in context: Context, completion: @escaping (Timeline<SnapshotEntry>) -> Void) {
        // the app reloads us when something changes; this is just a backstop
        completion(Timeline(entries: [SnapshotEntry(date: .now, snap: .load())], policy: .after(.now.addingTimeInterval(3600))))
    }
}

private func image(_ item: WidgetItem) -> UIImage? {
    guard let f = item.imageFile else { return nil }
    return UIImage(contentsOfFile: Shared.folder.appendingPathComponent(f).path)
}

private func link(_ item: WidgetItem) -> URL {
    URL(string: "couch://title/\(item.type)/\(item.id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? item.id)")!
}

/// A title's picture, edge to edge, with its name and how far in you are
/// along the foot. `hero`: the big one (larger type, a play mark).
struct Card: View {
    let item: WidgetItem
    var hero = false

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
            if hero {
                Image(systemName: "play.fill")
                    .font(.system(size: 11, weight: .bold))
                    .frame(width: 26, height: 26)
                    .background(.ultraThinMaterial, in: Circle())
                    .padding(10)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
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

struct ListWidgetView: View {
    let items: [WidgetItem]
    let pro: Bool
    let emptyText: String
    @Environment(\.widgetFamily) var family

    var body: some View {
        Group {
            if !pro {
                Locked()
            } else if items.isEmpty {
                Empty(text: emptyText)
            } else {
                switch family {
                case .systemSmall:
                    // the one you're on, edge to edge
                    Card(item: items[0], hero: true).widgetURL(link(items[0]))
                case .systemMedium:
                    // the one you're on, big, and the next one beside it
                    HStack(spacing: 0) {
                        Link(destination: link(items[0])) { Card(item: items[0], hero: true) }
                        if items.count > 1 {
                            Link(destination: link(items[1])) { Card(item: items[1]) }
                                .frame(width: 124)
                                .overlay(alignment: .leading) { Rectangle().fill(.black).frame(width: 2) }
                        }
                    }
                default:
                    // the one you're on across the top, the rest as lines
                    VStack(spacing: 0) {
                        Link(destination: link(items[0])) { Card(item: items[0], hero: true) }
                        if items.count > 1 {
                            VStack(spacing: 10) {
                                ForEach(items.dropFirst().prefix(2)) { i in Link(destination: link(i)) { RowCard(item: i) } }
                            }
                            .padding(12)
                        }
                    }
                }
            }
        }
        .containerBackground(for: .widget) { Color.black }
    }
}

struct ContinueWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "continue", provider: SnapshotProvider()) { e in
            ListWidgetView(items: e.snap.continueWatching, pro: e.snap.pro, emptyText: "start something and it shows up here")
        }
        .configurationDisplayName("Continue Watching")
        .description("Pick up where you left off.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
        .contentMarginsDisabled()
    }
}

struct MyListWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "mylist", provider: SnapshotProvider()) { e in
            ListWidgetView(items: e.snap.myList, pro: e.snap.pro, emptyText: "add titles to My List")
        }
        .configurationDisplayName("My List")
        .description("What you saved for later.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
        .contentMarginsDisabled()
    }
}
