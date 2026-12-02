// The walkie-talkie for a couch: hold the button, say something, everyone
// watching with you hears it over the film (which dips while anyone talks).
// Voice goes as small pieces (a tenth of a second each, 16 kHz, the old
// telephone coding so both the phone and the PC can read it with no extra
// code) over the couch's live line; nothing is recorded or kept.

import AVFoundation
import Foundation

@MainActor
final class Voice {
    static let shared = Voice()

    /// where pieces of my voice go (the couch's live line)
    var send: (([String: Any]) -> Void)?
    private(set) var talking = false

    private let rate = 16_000.0
    private lazy var format = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: rate, channels: 1, interleaved: false)!
    private var out: AVAudioEngine?
    private var voices: [String: AVAudioPlayerNode] = [:]
    private var mic: AVAudioEngine?
    private var seq = 0
    private var quiet: DispatchWorkItem?
    private var ducked = false
    private var recordReady = false

    private init() {}

    // MARK: the film dips while anyone talks

    private func active() {
        if !ducked {
            ducked = true
            Playback.shared.control("duck", value: true)
        }
        quiet?.cancel()
        let w = DispatchWorkItem { [weak self] in
            guard let self, !self.talking else { return }
            self.ducked = false
            Playback.shared.control("duck", value: false)
        }
        quiet = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: w)
    }

    // MARK: hearing the others

    private func engine() -> AVAudioEngine? {
        if let e = out, e.isRunning { return e }
        let e = AVAudioEngine()
        voices = [:]
        // (the mixer has to be part of the graph before it starts)
        _ = e.mainMixerNode
        do { try e.start() } catch { return nil }
        out = e
        return e
    }

    /// A piece of someone's voice arrived.
    func heard(from id: String, _ data: String) {
        guard !data.isEmpty, let bytes = Data(base64Encoded: data), !bytes.isEmpty, bytes.count <= 4000, let e = engine(),
              let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(bytes.count)), let ch = buf.floatChannelData?[0] else { return }
        buf.frameLength = AVAudioFrameCount(bytes.count)
        for (i, b) in bytes.enumerated() { ch[i] = Float(Self.decode(b)) / 32768 * 1.6 }
        let node: AVAudioPlayerNode
        if let n = voices[id] {
            node = n
        } else {
            node = AVAudioPlayerNode()
            e.attach(node)
            e.connect(node, to: e.mainMixerNode, format: format)
            voices[id] = node
        }
        node.scheduleBuffer(buf)
        if !node.isPlaying { node.play() }
        active()
    }

    // MARK: talking

    /// Hold to talk (true), let go (false).
    func talk(_ on: Bool) {
        if !on {
            guard talking else { return }
            talking = false
            mic?.inputNode.removeTap(onBus: 0)
            mic?.stop()
            mic = nil
            send?(["k": "v", "d": "", "q": seq, "e": true])
            active()
            return
        }
        guard !talking else { return }
        talking = true
        Task {
            guard await AVAudioApplication.requestRecordPermission() else {
                talking = false
                Playback.shared.control("note", value: "couch needs the microphone: allow it in Settings")
                return
            }
            // (still held after the question was answered?)
            guard talking else { return }
            begin()
        }
    }

    private func begin() {
        let s = AVAudioSession.sharedInstance()
        if !recordReady {
            // the film keeps playing out of the same speaker or headphones while the microphone is open
            do {
                try s.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothA2DP])
                try s.setActive(true)
                recordReady = true
            } catch {
                talking = false
                Playback.shared.control("note", value: "couldn't open the microphone")
                return
            }
            // (the change of route stops a running engine)
            out?.stop()
            out = nil
        }
        let e = AVAudioEngine()
        let input = e.inputNode
        let from = input.outputFormat(forBus: 0)
        guard from.sampleRate > 0, let conv = AVAudioConverter(from: from, to: format) else {
            talking = false
            return
        }
        var pending: [UInt8] = []
        let to = format
        input.installTap(onBus: 0, bufferSize: 2048, format: from) { [weak self] buf, _ in
            let cap = AVAudioFrameCount(Double(buf.frameLength) * to.sampleRate / from.sampleRate) + 32
            guard let small = AVAudioPCMBuffer(pcmFormat: to, frameCapacity: cap) else { return }
            var given = false
            var err: NSError?
            conv.convert(to: small, error: &err) { _, status in
                if given {
                    status.pointee = .noDataNow
                    return nil
                }
                given = true
                status.pointee = .haveData
                return buf
            }
            guard err == nil, let ch = small.floatChannelData?[0] else { return }
            for i in 0..<Int(small.frameLength) { pending.append(Self.encode(Int16(max(-1, min(1, ch[i])) * 32767))) }
            // a tenth of a second at a time
            while pending.count >= 1600 {
                let piece = Data(pending.prefix(1600)).base64EncodedString()
                pending.removeFirst(1600)
                Task { @MainActor in
                    guard let self, self.talking else { return }
                    self.seq += 1
                    self.send?(["k": "v", "d": piece, "q": self.seq])
                }
            }
        }
        do { try e.start() } catch {
            input.removeTap(onBus: 0)
            talking = false
            return
        }
        mic = e
        active()
    }

    /// The couch is over: back to how the film alone plays.
    func end() {
        talk(false)
        voices = [:]
        out?.stop()
        out = nil
        quiet?.cancel()
        if ducked {
            ducked = false
            Playback.shared.control("duck", value: false)
        }
        if recordReady {
            recordReady = false
            try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        }
    }

    // MARK: the telephone coding (G.711 µ-law): 16 bits to 8 and back

    nonisolated static func encode(_ s: Int16) -> UInt8 {
        var x = Int(s)
        let sign = x < 0 ? 0x80 : 0
        if x < 0 { x = -x }
        x = min(x, 32635) + 0x84
        var exp = 7
        var mask = 0x4000
        while exp > 0, x & mask == 0 {
            exp -= 1
            mask >>= 1
        }
        let mant = (x >> (exp + 3)) & 0x0F
        return UInt8(~(sign | (exp << 4) | mant) & 0xFF)
    }

    nonisolated static func decode(_ u: UInt8) -> Int16 {
        let v = Int(~u)
        let exp = (v >> 4) & 0x07
        let mant = v & 0x0F
        let x = (((mant << 3) + 0x84) << exp) - 0x84
        return Int16(v & 0x80 != 0 ? -x : x)
    }
}
