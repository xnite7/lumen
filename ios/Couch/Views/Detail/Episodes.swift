// Episodes by season: a season menu, then wide cards with the still, the
// story and how far you got. Tap plays; long-press picks a stream or marks it.

import SwiftUI
import WebKit

struct EpisodesSection: View {
    let meta: MetaDetail
    @Binding var season: Int
    var pickStream: (Episode) -> Void
    /// the episode just watched: ringed for a moment as the page comes to it
    var lit: String? = nil
    /// holding an episode's download button: choose the version
    var chooseDownload: (Episode) -> Void = { _ in }
    @State private var lib = Library.shared
    @State private var fillers = Fillers.shared
    @Environment(\.horizontalSizeClass) private var size

    /// a long anime: step over what isn't from the manga
    private var fillerSwitch: some View {
        let on = fillers.skipping(meta.id), n = fillers.count(meta.id, season: season)
        return VStack(alignment: .leading, spacing: 2) {
            Toggle("Skip filler", isOn: Binding(get: { on }, set: { v in withAnimation(.snappy) { fillers.skip(meta.id, v) } }))
                .font(.subheadline.weight(.semibold))
                .tint(.gray)
            Text((n == 0 ? "None in this season." : n == 1 ? "1 episode here isn't from the manga." : "\(n) episodes here aren't from the manga.") + " List by SkipTheFiller")
                .font(.caption).foregroundStyle(Theme.faint)
        }
        .padding(.horizontal, Theme.pad)
    }

    /// the name, and whether it's filler
    private func name(_ e: Episode) -> Text {
        let t = Text("\(e.episode ?? 0). \(e.label)")
        switch fillers.kind(meta.id, e) {
        case .filler: return Text("\(t)  \(Text("Filler").foregroundStyle(Theme.faint).fontWeight(.regular))")
        case .part: return Text("\(t)  \(Text("Part filler").foregroundStyle(Theme.faint).fontWeight(.regular))")
        case nil: return t
        }
    }
    private func shade(_ e: Episode) -> Double {
        !e.isOut ? 0.5 : fillers.skipping(meta.id) && fillers.kind(meta.id, e) == .filler ? 0.5 : 1
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 0) {
            Menu {
                Picker("Season", selection: $season) {
                    ForEach(meta.seasons, id: \.self) { s in
                        Text(s == 0 ? "Specials" : "Season \(s)").tag(s)
                    }
                }
            } label: {
                HStack(spacing: 6) {
                    Text(season == 0 ? "Specials" : "Season \(season)").font(.rowTitle)
                    Image(systemName: "chevron.down").font(.system(size: 13, weight: .bold))
                }
                .foregroundStyle(.white)
            }
            // the whole season, watched (or not) in one go
            let seen = lib.seasonWatched(meta, season)
            Spacer(minLength: 8)
            SeasonDownloadButton(meta: meta, season: season)
            Button {
                withAnimation(.snappy) { lib.setSeasonWatched(meta, season, !seen) }
                HUD.show(seen ? "eye.slash" : "checkmark.circle.fill", seen ? "Season marked unwatched" : "Season marked watched")
            } label: {
                Label(seen ? "Watched" : "Mark season watched", systemImage: seen ? "checkmark.circle.fill" : "checkmark.circle")
                    .font(.footnote.weight(.semibold))
                    .padding(.horizontal, 11).frame(height: 32)
                    .glass(Capsule())
            }
            .buttonStyle(PressScale())
            .foregroundStyle(seen ? Theme.dim : .white)
            }
            .padding(.horizontal, Theme.pad)
            if fillers.any(meta.id) { fillerSwitch }

            if size == .regular {
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(alignment: .top, spacing: 14) {
                        ForEach(meta.episodes(season)) { e in card(e).frame(width: 300).id("ep:\(e.id)").overlay(ring(e)) }
                    }
                    .padding(.horizontal, Theme.pad)
                }
            } else {
                LazyVStack(spacing: 18) {
                    ForEach(meta.episodes(season)) { e in row(e).id("ep:\(e.id)").overlay(ring(e).padding(-8)) }
                }
                .padding(.horizontal, Theme.pad)
            }
        }
        .animation(.snappy, value: season)
        .task(id: meta.id) { await fillers.ask(meta) }
    }

    private func ring(_ e: Episode) -> some View {
        RoundedRectangle(cornerRadius: 14, style: .continuous)
            .strokeBorder(.white, lineWidth: 1.5)
            .opacity(lit == e.id ? 1 : 0)
            .animation(.easeInOut(duration: 0.45), value: lit)
            .allowsHitTesting(false)
    }

    private func progress(_ e: Episode) -> Double {
        if lib.isWatched(e.id) { return 1 }
        if let p = lib.resume(meta.id), p.videoId == e.id { return p.fraction }
        return 0
    }

    private func still(_ e: Episode) -> some View {
        ZStack(alignment: .bottom) {
            Art(url: e.thumbnail.flatMap(URL.init(string:)) ?? meta.backdropURL)
                .aspectRatio(16 / 9, contentMode: .fill)
            if e.isOut {
                Image(systemName: "play.fill")
                    .font(.system(size: 12, weight: .bold))
                    .frame(width: 30, height: 30)
                    .background(.ultraThinMaterial, in: Circle())
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            let p = progress(e)
            if p > 0 { ProgressBar(value: p).frame(height: 3) }
        }
        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
    }

    private func row(_ e: Episode) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 12) {
                Button { play(e) } label: {
                    HStack(spacing: 12) {
                        still(e).frame(width: 140, height: 79)
                        VStack(alignment: .leading, spacing: 3) {
                            name(e).font(.subheadline.weight(.semibold)).lineLimit(2)
                            Text(when(e)).font(.caption).foregroundStyle(Theme.faint)
                        }
                        Spacer(minLength: 0)
                    }
                    .multilineTextAlignment(.leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressScale())
                .contextMenu { menu(e) }
                // (beside the row, not in it: held, it opens its own list, and with the row's menu
                // coming up at the same time the two got in each other's way)
                if e.isOut { DownloadButton(meta: meta, episode: e, stacked: false) { chooseDownload(e) } }
                mark(e)
            }
            if let a = e.about, !a.isEmpty {
                Text(a).font(.footnote).foregroundStyle(Theme.dim).lineLimit(3)
                    .multilineTextAlignment(.leading)
                    .contentShape(Rectangle())
                    .onTapGesture { play(e) }
            }
        }
        .disabled(!e.isOut)
        .opacity(shade(e))
    }

    /// watched, or in the middle of it (a tap calls it finished)
    @ViewBuilder private func mark(_ e: Episode) -> some View {
        if lib.isWatched(e.id) {
            Image(systemName: "checkmark.circle.fill").foregroundStyle(Theme.dim)
        } else if let p = lib.resume(meta.id), p.videoId == e.id, p.fraction > 0.01 {
            Image(systemName: "checkmark.circle").font(.system(size: 20)).foregroundStyle(.white)
                .frame(width: 40, height: 44).contentShape(Rectangle())
                .onTapGesture {
                    withAnimation(.snappy) { lib.finish(meta.id) }
                    HUD.show("checkmark.circle.fill", "Episode marked finished")
                }
                .accessibilityLabel("Mark as finished")
                .accessibilityAddTraits(.isButton)
        }
    }

    private func card(_ e: Episode) -> some View {
        Button { play(e) } label: {
            VStack(alignment: .leading, spacing: 6) {
                still(e).frame(height: 169)
                name(e).font(.subheadline.weight(.semibold)).lineLimit(1)
                if let a = e.about { Text(a).font(.caption).foregroundStyle(Theme.dim).lineLimit(3) }
            }
            .multilineTextAlignment(.leading)
        }
        .buttonStyle(PressScale())
        .disabled(!e.isOut)
        .opacity(shade(e))
        .contextMenu { menu(e) }
    }

    @ViewBuilder
    private func menu(_ e: Episode) -> some View {
        Button { pickStream(e) } label: { Label("Choose how to watch", systemImage: "slider.horizontal.3") }
        DownloadMenu(meta: meta, episode: e, choose: { chooseDownload(e) })
        if let p = lib.resume(meta.id), p.videoId == e.id, !lib.isWatched(e.id) {
            Button { lib.finish(meta.id) } label: { Label("Mark as finished", systemImage: "checkmark.circle") }
        } else if lib.isWatched(e.id) {
            Button { lib.markWatched(e.id, false) } label: { Label("Mark as unwatched", systemImage: "eye.slash") }
        } else {
            Button { lib.markWatched(e.id, true) } label: { Label("Mark as watched", systemImage: "checkmark") }
        }
    }

    private func when(_ e: Episode) -> String {
        guard let d = e.releaseDate else { return "" }
        let f = DateFormatter()
        f.dateStyle = .medium
        return e.isOut ? f.string(from: d) : "Coming \(f.string(from: d))"
    }

    private func play(_ e: Episode) {
        Task { await Playback.shared.play(meta, episode: e) }
    }
}

// (these two are views of their own so that a download getting further along redraws only them,
// not every episode on the page)

/// The rest of the season, onto the phone (gone once there's nothing left to get).
private struct SeasonDownloadButton: View {
    let meta: MetaDetail
    let season: Int
    @State private var dl = Downloads.shared

    var body: some View {
        let left = dl.missing(meta, season: season).count
        let busy = dl.seasons.contains("\(meta.id):\(season)")
        if left > 0 || busy {
            Button { Task { await dl.start(meta, season: season) } } label: {
                Group {
                    if busy { ProgressView().controlSize(.small).tint(.white) } else { Image(systemName: "arrow.down.to.line").font(.footnote.weight(.semibold)) }
                }
                .frame(width: 32, height: 32)
                .glass(Circle())
            }
            .buttonStyle(PressScale())
            .foregroundStyle(.white)
            .disabled(busy)
            .padding(.trailing, 8)
            .accessibilityLabel("Download \(left) episodes of this season")
        }
    }
}

/// An episode's downloads, in the menu that comes up when it's held.
private struct DownloadMenu: View {
    let meta: MetaDetail
    let episode: Episode
    let choose: () -> Void
    @State private var dl = Downloads.shared

    var body: some View {
        if dl.item(episode.id)?.done == true {
            Button(role: .destructive) { dl.remove(episode.id) } label: { Label("Delete download", systemImage: "trash") }
        } else {
            Button { Task { await dl.start(meta, episode: episode) } } label: { Label("Download", systemImage: "arrow.down.circle") }
            Button(action: choose) { Label("Choose what to download", systemImage: "arrow.down.circle.dotted") }
        }
    }
}

/// Every way to watch a title, in plain words: best first, no server names or file names.
/// Picking one closes the sheet first and plays once it's gone (playing over a closing sheet crashed).
struct StreamPicker: View {
    let target: StreamTarget
    var onPick: (Stream) -> Void = { _ in }
    @State private var all: [Stream] = []
    @State private var done = false
    @State private var sources = Sources.shared
    @Environment(\.dismiss) private var dismiss

    private var wanted: [String] { Sources.wantedAudio }
    /// best for you first: sound you can follow, then picture
    private var sorted: [Stream] {
        var seen = Set<String>()
        return all.filter { st in
            // the same release from two places shows once
            let k = (st.behaviorHints?.filename ?? st.url ?? st.id).lowercased()
            return seen.insert(k).inserted
        }
        .sorted { ($0.suits(wanted), $0.rank) > ($1.suits(wanted), $1.rank) }
    }

    var body: some View {
        NavigationStack {
            List {
                if !sources.any {
                    ContentUnavailableView {
                        Label("Nothing to play from yet", systemImage: "play.slash")
                    } description: {
                        Text("Set up where couch plays from in Settings → Sources.")
                    }
                }
                let list = sorted
                ForEach(Array(list.enumerated()), id: \.offset) { i, st in
                    Button {
                        onPick(st)
                        dismiss()
                    } label: { StreamRow(stream: st, best: i == 0, wanted: wanted) }
                    .listRowBackground(i == 0 ? Color.white.opacity(0.08) : Color.white.opacity(0.03))
                }
                if done && list.isEmpty && sources.any {
                    ContentUnavailableView("Not available right now", systemImage: "film.stack", description: Text("Try again in a bit, it might show up soon."))
                }
            }
            .scrollContentBackground(.hidden)
            .background(Theme.bg)
            .overlay { if !done && all.isEmpty && sources.any { ProgressView("finding ways to watch…").foregroundStyle(Theme.dim) } }
            .navigationTitle(target.episode.map { "\(target.meta.name) · \($0.code)" } ?? target.meta.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .task {
            for await (_, r) in sources.streams(target.meta.type, target.episode?.id ?? target.meta.id) {
                if case .success(let l) = r { all += l.filter(\.playable) }
            }
            done = true
        }
    }
}

/// One way to watch, said simply: the picture (4K / Full HD / HD), the sound's language, how big it is.
struct StreamRow: View {
    let stream: Stream
    var best = false
    var wanted: [String] = []

    private var picture: String {
        switch stream.quality {
        case "4K": return "4K"
        case "1080p": return "Full HD"
        case "720p": return "HD"
        case "480p": return "SD"
        default: return "Standard"
        }
    }
    private var sound: String {
        let l = stream.spoken
        let names = ["eng": "English", "rus": "Russian", "ara": "Arabic", "fre": "French", "spa": "Spanish", "ger": "German", "ita": "Italian", "por": "Portuguese", "tur": "Turkish", "hin": "Hindi", "jpn": "Japanese", "kor": "Korean", "chi": "Chinese", "pol": "Polish", "ukr": "Ukrainian"]
        if l.isEmpty { return "Original audio" }
        if l.contains("multi") { return "Several languages" }
        let mine = l.filter { wanted.contains($0) }.compactMap { names[$0] }
        if !mine.isEmpty { return mine.sorted().joined(separator: " · ") }
        return (l.compactMap { names[$0] }.sorted().first.map { "\($0) dub" }) ?? "Other language"
    }

    var body: some View {
        HStack(spacing: 12) {
            Text(picture)
                .font(.system(size: 13, weight: .heavy))
                .frame(width: 66, height: 40)
                .background(stream.quality == "4K" ? AnyShapeStyle(.white) : AnyShapeStyle(Color.white.opacity(0.12)), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                .foregroundStyle(stream.quality == "4K" ? .black : .white)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    if best { Text("Best pick").font(.subheadline.weight(.bold)) }
                    else { Text(sound).font(.subheadline.weight(.semibold)) }
                    if let h = stream.hdr { Text(h == "Dolby Vision" ? "Dolby Vision" : "HDR").font(.caption2.weight(.bold)).padding(.horizontal, 5).padding(.vertical, 2).background(Color.white.opacity(0.14), in: Capsule()) }
                }
                Text([best ? sound : nil, stream.size].compactMap { $0 }.joined(separator: " · "))
                    .font(.caption).foregroundStyle(stream.suits(wanted) == 0 ? Color.orange.opacity(0.85) : Theme.dim)
            }
            Spacer(minLength: 0)
            Image(systemName: "play.fill").font(.footnote).foregroundStyle(Theme.dim)
        }
        .foregroundStyle(.white)
        .padding(.vertical, 4)
        .contentShape(Rectangle())
    }
}

struct Tag: View {
    let text: String
    init(_ t: String) { text = t }
    var body: some View {
        Text(text)
            .font(.caption2.weight(.bold))
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: 5))
    }
}

/// The trailer (YouTube), in a sheet.
struct TrailerSheet: View {
    let id: String
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        ZStack(alignment: .topTrailing) {
            Color.black.ignoresSafeArea()
            YouTubePlayer(id: id).aspectRatio(16 / 9, contentMode: .fit).frame(maxHeight: .infinity)
            Button { dismiss() } label: { RoundIcon(symbol: "xmark", size: 36) }.padding()
        }
        .presentationBackground(.black)
    }
}

/// The trailer on the title page: a 16:9 still with a play button, which turns into the video when tapped.
struct TrailerEmbed: View {
    let id: String
    @State private var playing = false
    @State private var still: URL?
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Trailer").font(.rowTitle)
            ZStack {
                Color.white.opacity(0.06)
                if playing {
                    YouTubePlayer(id: id)
                } else {
                    Button { withAnimation(.easeInOut(duration: 0.2)) { playing = true } } label: {
                        ZStack {
                            AsyncImage(url: still ?? URL(string: "https://i.ytimg.com/vi/\(id)/maxresdefault.jpg")) { phase in
                                switch phase {
                                case .success(let img):
                                    img.resizable().scaledToFill()
                                case .failure:
                                    // (no big still for this one: the smaller one, which every video has)
                                    Color.clear.onAppear { if still == nil { still = URL(string: "https://i.ytimg.com/vi/\(id)/hqdefault.jpg") } }
                                default:
                                    Color.clear
                                }
                            }
                            LinearGradient(colors: [.clear, .black.opacity(0.35)], startPoint: .center, endPoint: .bottom)
                            Image(systemName: "play.fill")
                                .font(.system(size: 22, weight: .regular))
                                .foregroundStyle(.white)
                                .offset(x: 2)
                                .frame(width: 58, height: 58)
                                .background(.ultraThinMaterial, in: Circle())
                                .environment(\.colorScheme, .dark)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Play trailer")
                }
            }
            .aspectRatio(16 / 9, contentMode: .fit)
            .frame(maxWidth: .infinity)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
    }
}

struct YouTubePlayer: UIViewRepresentable {
    let id: String
    func makeUIView(context: Context) -> WKWebView {
        let c = WKWebViewConfiguration()
        c.allowsInlineMediaPlayback = true
        c.mediaTypesRequiringUserActionForPlayback = []
        let w = WKWebView(frame: .zero, configuration: c)
        w.isOpaque = false
        w.backgroundColor = .black
        w.scrollView.isScrollEnabled = false
        let html = """
        <html><head><meta name="viewport" content="width=device-width,initial-scale=1"><style>html,body{margin:0;background:#000;height:100%}iframe{border:0;width:100%;height:100%}</style></head>
        <body><iframe src="https://www.youtube-nocookie.com/embed/\(id)?autoplay=1&playsinline=1&rel=0&modestbranding=1" allow="autoplay; encrypted-media; picture-in-picture" allowfullscreen></iframe></body></html>
        """
        w.loadHTMLString(html, baseURL: URL(string: "https://couch.midnite.app"))
        return w
    }
    func updateUIView(_ v: WKWebView, context: Context) {}
}
