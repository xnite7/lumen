// Downloads, on screen: the button on a title (and on each episode), the
// card in My Couch, and the page with everything that's on the phone.

import SwiftUI

/// Download a film or an episode: a tap gets couch's pick, holding lets you choose.
/// While it downloads it shows how far along it is (a tap pauses or carries on).
struct DownloadButton: View {
    let meta: MetaDetail
    let episode: Episode?
    /// the big one under Play, or the small one on an episode
    var stacked = true
    var choose: () -> Void = {}
    @State private var dl = Downloads.shared

    private var id: String { episode?.id ?? meta.id }
    private var item: Downloads.Item? { dl.item(id) }
    private var finding: Bool { dl.finding.contains(id) }

    var body: some View {
        content
            .contentShape(Rectangle())
            .onTapGesture { tap() }
            .onLongPressGesture(minimumDuration: 0.4) { choose() }
            .sensoryFeedback(.success, trigger: item?.done == true)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(words)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction(named: "Choose what to download") { choose() }
    }

    @ViewBuilder private var content: some View {
        if stacked {
            VStack(spacing: 5) {
                glyph(size: 20).frame(height: 24)
                Text(title).font(.caption2.weight(.medium)).foregroundStyle(.white.opacity(0.88)).lineLimit(1)
            }
            .frame(maxWidth: .infinity).frame(height: 52)
        } else {
            glyph(size: 17).frame(width: 40, height: 44)
        }
    }

    @ViewBuilder private func glyph(size: CGFloat) -> some View {
        if let i = item, !i.done, i.failed == nil, !i.paused {
            // a ring that fills as it comes in
            ZStack {
                Circle().stroke(.white.opacity(0.2), lineWidth: 2)
                Circle().trim(from: 0, to: max(0.03, i.fraction)).stroke(.white, style: StrokeStyle(lineWidth: 2, lineCap: .round)).rotationEffect(.degrees(-90))
                Image(systemName: "pause.fill").font(.system(size: size * 0.4, weight: .bold))
            }
            .frame(width: size + 2, height: size + 2)
            .animation(.linear(duration: 0.3), value: i.fraction)
        } else if finding {
            ProgressView().controlSize(.small).tint(.white)
        } else {
            Image(systemName: symbol).font(.system(size: size, weight: .medium))
                .contentTransition(.symbolEffect(.replace))
                .foregroundStyle(item?.failed != nil ? Color.orange : .white)
        }
    }

    private var symbol: String {
        guard let i = item else { return "arrow.down.circle" }
        if i.done { return "checkmark.circle.fill" }
        if i.failed != nil { return "exclamationmark.arrow.circlepath" }
        return "arrow.down.circle.dotted"
    }
    private var title: String {
        guard let i = item else { return "Download" }
        if i.done { return "Downloaded" }
        if i.failed != nil { return "Try again" }
        if i.paused { return "Paused" }
        return "\(Int(i.fraction * 100))%"
    }
    private var words: String {
        guard let i = item else { return "Download" }
        if i.done { return "Downloaded" }
        if i.failed != nil { return "Download stopped, try again" }
        if i.paused { return "Download paused" }
        return "Downloading, \(Int(i.fraction * 100)) percent"
    }

    private func tap() {
        guard let i = item else {
            Task { await dl.start(meta, episode: episode) }
            return
        }
        if i.done { HUD.show("checkmark.circle.fill", "Downloaded: it plays with no internet") }
        else if i.paused || i.failed != nil { dl.resume(id) }
        else { dl.pause(id) }
    }
}

/// In My Couch: what's on the phone.
struct DownloadsCard: View {
    @State private var dl = Downloads.shared
    var body: some View {
        let going = dl.items.filter { !$0.done && !$0.paused && $0.failed == nil }
        NavigationLink(value: Page.downloads) {
            HStack(spacing: 14) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Color.white.opacity(0.1))
                    Image(systemName: "arrow.down.circle.fill").font(.system(size: 24, weight: .semibold))
                }
                .frame(width: 54, height: 54)
                VStack(alignment: .leading, spacing: 3) {
                    Text("Downloads").font(.headline)
                    Text(going.isEmpty
                         ? "\(dl.items.filter(\.done).count) on this phone · \(ByteCountFormatter.string(fromByteCount: dl.used, countStyle: .file))"
                         : "\(going.count) downloading…")
                        .font(.subheadline).foregroundStyle(Theme.dim)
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

/// Everything downloaded (and downloading): tap to play, swipe to delete.
struct DownloadsView: View {
    @State private var dl = Downloads.shared
    @State private var clearing = false

    var body: some View {
        List {
            if dl.items.isEmpty {
                ContentUnavailableView {
                    Label("Nothing downloaded", systemImage: "arrow.down.circle")
                } description: {
                    Text("Tap Download on a film or an episode to watch it with no internet. Hold it to choose the version.")
                }
                .listRowBackground(Color.clear)
            }
            ForEach(dl.items) { i in
                Button { play(i) } label: { row(i) }
                    .buttonStyle(.plain)
                    .listRowBackground(Color.clear)
                    .swipeActions {
                        Button(role: .destructive) { withAnimation { dl.remove(i.id) } } label: { Label("Delete", systemImage: "trash") }
                    }
                    .contextMenu {
                        if !i.done {
                            if i.paused || i.failed != nil {
                                Button { dl.resume(i.id) } label: { Label("Carry on", systemImage: "arrow.down.circle") }
                            } else {
                                Button { dl.pause(i.id) } label: { Label("Pause", systemImage: "pause") }
                            }
                        }
                        Button(role: .destructive) { withAnimation { dl.remove(i.id) } } label: { Label("Delete", systemImage: "trash") }
                    }
            }
            if !dl.items.isEmpty, let free = Downloads.free() {
                Text("\(ByteCountFormatter.string(fromByteCount: dl.used, countStyle: .file)) used · \(ByteCountFormatter.string(fromByteCount: free, countStyle: .file)) free")
                    .font(.footnote).foregroundStyle(Theme.faint)
                    .frame(maxWidth: .infinity)
                    .listRowBackground(Color.clear)
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Theme.bg)
        .navigationTitle("Downloads")
        .toolbar {
            if !dl.items.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Delete all", role: .destructive) { clearing = true }
                }
            }
        }
        .confirmationDialog("Delete every download?", isPresented: $clearing, titleVisibility: .visible) {
            Button("Delete all", role: .destructive) { withAnimation { dl.removeAll() } }
        }
    }

    private func row(_ i: Downloads.Item) -> some View {
        HStack(spacing: 12) {
            Art(url: i.art)
                .aspectRatio(16 / 9, contentMode: .fill)
                .frame(width: 120, height: 68)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay {
                    if i.done {
                        Image(systemName: "play.fill").font(.system(size: 12, weight: .bold))
                            .frame(width: 28, height: 28).background(.ultraThinMaterial, in: Circle())
                    }
                }
            VStack(alignment: .leading, spacing: 3) {
                Text(i.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                if let e = i.episode { Text("\(e.code) · \(e.label)").font(.caption).foregroundStyle(Theme.dim).lineLimit(1) }
                if i.done {
                    Text(i.about).font(.caption).foregroundStyle(Theme.faint)
                } else if let f = i.failed {
                    Text("\(f) · tap to try again").font(.caption).foregroundStyle(.orange)
                } else {
                    ProgressBar(value: i.fraction).frame(height: 3).clipShape(Capsule()).padding(.top, 3)
                    Text(i.paused ? "Paused · \(Int(i.fraction * 100))%" : progressWords(i)).font(.caption).foregroundStyle(Theme.faint)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
    }

    private func progressWords(_ i: Downloads.Item) -> String {
        let got = ByteCountFormatter.string(fromByteCount: i.got, countStyle: .file)
        if i.got == 0 { return dl.waitingForWifi ? "Waiting for Wi‑Fi" : "Waiting its turn" }
        guard i.total > 0 else { return got }
        return "\(got) of \(ByteCountFormatter.string(fromByteCount: i.total, countStyle: .file))"
    }

    private func play(_ i: Downloads.Item) {
        guard i.done else {
            if i.paused || i.failed != nil { dl.resume(i.id) } else { dl.pause(i.id) }
            return
        }
        Task { await Playback.shared.play(i.meta, episode: i.episode) }
    }
}
