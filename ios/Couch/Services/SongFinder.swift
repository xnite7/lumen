// "What's this song?" while you watch: couch listens for a few seconds
// (through the microphone, with Shazam's catalogue) and tells you what's
// playing in the film. It works when the sound comes out of the speaker;
// with headphones on there's nothing for the microphone to hear.

import AVFAudio
import ShazamKit
import SwiftUI

@MainActor @Observable
final class SongFinder {
    static let shared = SongFinder()

    struct Song: Codable, Hashable, Identifiable {
        var id: String
        var title: String
        var artist: String
        var art: URL?
        var link: URL?
        /// where in the film it was heard (seconds), and in which title
        var at: Double?
        var titleId: String?
    }
    enum State: Equatable { case idle, listening, found(Song), nothing(String) }

    private(set) var state: State = .idle
    /// the songs found so far, newest first (kept on the phone)
    private(set) var songs: [Song] = (UserDefaults.standard.data(forKey: "songs.found")).flatMap { try? JSONDecoder().decode([Song].self, from: $0) } ?? []
    private var task: Task<Void, Never>?

    func songs(in titleId: String) -> [Song] { songs.filter { $0.titleId == titleId } }

    func dismiss() {
        task?.cancel()
        withAnimation(.snappy) { state = .idle }
    }

    /// Listen for what's playing (up to about twelve seconds).
    func listen(titleId: String?, at: Double?) {
        guard state != .listening else { return }
        task?.cancel()
        task = Task {
            withAnimation(.snappy) { state = .listening }
            guard await AVAudioApplication.requestRecordPermission() else {
                finish(.nothing("couch needs the microphone to hear the song. Allow it in Settings."))
                return
            }
            let audio = AVAudioSession.sharedInstance()
            let phones = audio.currentRoute.outputs.contains { [.headphones, .bluetoothA2DP, .bluetoothHFP, .bluetoothLE, .airPlay].contains($0.portType) }
            if phones {
                finish(.nothing("This works when the sound comes from the speaker, not headphones."))
                return
            }
            // (the film keeps playing while the microphone is open)
            try? audio.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .mixWithOthers, .allowBluetoothA2DP])
            try? audio.setActive(true)
            defer { try? audio.setCategory(.playback, mode: .moviePlayback) }
            let session = SHManagedSession()
            let result = await session.result()
            session.cancel()
            guard !Task.isCancelled else { return }
            switch result {
            case .match(let m):
                guard let item = m.mediaItems.first, let title = item.title else { finish(.nothing("Couldn't place that one.")); return }
                let song = Song(id: item.shazamID ?? UUID().uuidString, title: title, artist: item.artist ?? "", art: item.artworkURL,
                                link: item.appleMusicURL ?? item.webURL, at: at, titleId: titleId)
                songs = [song] + songs.filter { $0.id != song.id || $0.titleId != song.titleId }.prefix(199)
                if let d = try? JSONEncoder().encode(songs) { UserDefaults.standard.set(d, forKey: "songs.found") }
                finish(.found(song), hold: 14)
            case .noMatch:
                finish(.nothing("Couldn't place that one. Try again while the music is louder."))
            case .error:
                finish(.nothing("Couldn't listen just now."))
            }
        }
    }

    private func finish(_ s: State, hold: Double = 4) {
        withAnimation(.snappy) { state = s }
        task = Task {
            try? await Task.sleep(for: .seconds(hold))
            guard !Task.isCancelled else { return }
            withAnimation(.snappy) { state = .idle }
        }
    }
}

/// The card over the film: listening, then the song (or that it couldn't be placed).
struct SongCard: View {
    @State private var finder = SongFinder.shared
    @State private var beat = false

    var body: some View {
                Group {
                    switch finder.state {
                    case .idle:
                        EmptyView()
                    case .listening:
                        HStack(spacing: 10) {
                            Image(systemName: "waveform").font(.system(size: 18, weight: .semibold))
                                .symbolEffect(.variableColor.iterative, options: .repeating)
                            Text("Listening for the song").font(.subheadline.weight(.semibold))
                        }
                        .padding(.horizontal, 14).frame(height: 46)
                        .background(.ultraThinMaterial, in: Capsule())
                    case .found(let s):
                        HStack(spacing: 12) {
                            AsyncImage(url: s.art) { $0.resizable().scaledToFill() } placeholder: {
                                Color(white: 0.2).overlay(Image(systemName: "music.note"))
                            }
                            .frame(width: 52, height: 52).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            VStack(alignment: .leading, spacing: 2) {
                                Text("PLAYING NOW").font(.system(size: 10, weight: .heavy)).kerning(1).foregroundStyle(.white.opacity(0.6))
                                Text(s.title).font(.subheadline.weight(.bold)).lineLimit(1)
                                Text(s.artist).font(.footnote).foregroundStyle(.white.opacity(0.75)).lineLimit(1)
                            }
                            .frame(maxWidth: 190, alignment: .leading)
                            if let l = s.link {
                                Link(destination: l) {
                                    Image(systemName: "arrow.up.right").font(.system(size: 14, weight: .bold))
                                        .frame(width: 34, height: 34).background(.white.opacity(0.16), in: Circle())
                                }
                                .accessibilityLabel("Open the song")
                            }
                            Button { finder.dismiss() } label: {
                                Image(systemName: "xmark").font(.system(size: 12, weight: .bold)).frame(width: 28, height: 34)
                            }
                            .accessibilityLabel("Close")
                        }
                        .padding(10)
                        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    case .nothing(let why):
                        Text(why).font(.footnote.weight(.medium)).multilineTextAlignment(.leading)
                            .padding(.horizontal, 14).padding(.vertical, 12)
                            .frame(maxWidth: 280, alignment: .leading)
                            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    }
                }
                .foregroundStyle(.white)
                .environment(\.colorScheme, .dark)
                .transition(.move(edge: .trailing).combined(with: .opacity))
    }
}

/// The card, for the player (which is UIKit) to lay over the film.
@MainActor
func makeSongCard() -> UIViewController {
    let h = UIHostingController(rootView: SongCard())
    h.view.backgroundColor = .clear
    // (only as big as the card: with nothing showing it covers nothing, so the film's own controls keep their touches)
    h.sizingOptions = [.intrinsicContentSize]
    h.safeAreaRegions = []
    return h
}

/// A view that lets touches through wherever it has nothing to press.
final class PassThroughView: UIView {
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        let v = super.hitTest(point, with: event)
        return v === self ? nil : v
    }
}
