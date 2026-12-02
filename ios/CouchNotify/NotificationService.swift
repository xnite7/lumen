// Runs for a moment when a couch notification arrives: fetches the picture
// it names (a title's poster, a friend's face) and puts it on the banner.
// If the picture can't be had in time the banner goes out without it.

import UserNotifications

final class NotificationService: UNNotificationServiceExtension {
    private var deliver: ((UNNotificationContent) -> Void)?
    private var best: UNMutableNotificationContent?

    override func didReceive(_ request: UNNotificationRequest, withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void) {
        deliver = contentHandler
        best = request.content.mutableCopy() as? UNMutableNotificationContent
        guard let best, let link = request.content.userInfo["img"] as? String, let url = URL(string: link), url.scheme == "https" else {
            contentHandler(request.content)
            return
        }
        URLSession.shared.downloadTask(with: url) { [weak self] file, res, _ in
            defer { self?.done() }
            guard let file, (res as? HTTPURLResponse)?.statusCode == 200 else { return }
            // (the attachment needs a file with a picture's extension)
            let ext = res?.mimeType == "image/png" ? "png" : res?.mimeType == "image/gif" ? "gif" : "jpg"
            let kept = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "." + ext)
            guard (try? FileManager.default.moveItem(at: file, to: kept)) != nil,
                  let a = try? UNNotificationAttachment(identifier: "picture", url: kept) else { return }
            best.attachments = [a]
        }.resume()
    }

    /// out of time: send what there is
    override func serviceExtensionTimeWillExpire() { done() }

    private func done() {
        guard let d = deliver, let best else { return }
        deliver = nil
        d(best)
    }
}
