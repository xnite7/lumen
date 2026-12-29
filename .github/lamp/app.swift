// Is lamp there in App Store Connect? Only looks, changes nothing.
import CryptoKit
import Foundation

let e = ProcessInfo.processInfo.environment
func b64(_ d: Data) -> String {
    d.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
}
let now = Int(Date().timeIntervalSince1970)
let head = try JSONSerialization.data(withJSONObject: ["alg": "ES256", "kid": e["KID"]!, "typ": "JWT"])
let body = try JSONSerialization.data(withJSONObject: ["iss": e["ISS"]!, "iat": now, "exp": now + 600, "aud": "appstoreconnect-v1"] as [String: Any])
let text = b64(head) + "." + b64(body)
let key = try P256.Signing.PrivateKey(pemRepresentation: e["P8"]!)
let sign = try key.signature(for: Data(text.utf8)).rawRepresentation

var c = URLComponents(string: "https://api.appstoreconnect.apple.com/v1/apps")!
c.queryItems = [URLQueryItem(name: "filter[bundleId]", value: "com.midnite.lamp"), URLQueryItem(name: "fields[apps]", value: "name,bundleId")]
var r = URLRequest(url: c.url!)
r.setValue("Bearer \(text).\(b64(sign))", forHTTPHeaderField: "Authorization")
let (d, a) = try await URLSession.shared.data(for: r)
let code = (a as! HTTPURLResponse).statusCode
let apps = ((try? JSONSerialization.jsonObject(with: d)) as? [String: Any])?["data"] as? [[String: Any]] ?? []
let mine = apps.compactMap { $0["attributes"] as? [String: Any] }.first { $0["bundleId"] as? String == "com.midnite.lamp" }
guard code == 200, let mine else {
    print(code == 200 ? "::error::the app isn't in App Store Connect yet (com.midnite.lamp)" : "::error::App Store Connect said \(code)")
    exit(1)
}
print("found:", mine["name"] ?? "")
