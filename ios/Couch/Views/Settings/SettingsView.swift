// Settings: your sources (the servers couch plays from), your account, Pro.

import AuthenticationServices
import PhotosUI
import SwiftUI
import TipKit

struct SettingsView: View {
    @State private var account = Account.shared
    @State private var sources = Sources.shared
    @State private var router = Router.shared
    @State private var signingIn = false
    @State private var error: String?
    @State private var simkl = Simkl.shared
    @State private var linking = false
    @State private var showTouches = UserDefaults.standard.bool(forKey: "debug.touches")
    @State private var naming = false
    @State private var picItem: PhotosPickerItem?
    @State private var picBusy = false
    @State private var crew = Crew.shared
    @State private var deleting = false
    @AppStorage("pref.autoplayNext") private var autoplayNext = true
    @AppStorage("pref.skip") private var skip = 10
    @AppStorage("pref.audio") private var audio = ""
    @AppStorage("pref.voices") private var voices = false
    @AppStorage("pref.subs") private var subs = ""
    @AppStorage("pref.subsOn") private var subsOn = true
    @AppStorage("pref.previews") private var previews = true
    @AppStorage("pref.previewSubs") private var previewSubs = true
    @AppStorage("pref.maxQuality") private var maxQuality = "any"
    @AppStorage("pref.autoPip") private var autoPip = true
    @State private var cleared = false
    @State private var notes = Notes.shared
    @State private var icon: String? = UIApplication.shared.alternateIconName

    /// Apple's or Google's sign-in on this account: joined (swipe to take it off), or a button to add it
    @ViewBuilder private func signInRow(apple: Bool) -> some View {
        let on = apple ? account.ways.apple : account.ways.google
        let word = apple ? "Apple" : "Google"
        // (the one you signed up with can't come off: it's the account itself)
        let own = account.personId?.hasPrefix(apple ? "ap-" : "go-") == true
        if on {
            accountRow(apple ? "apple.logo" : "g.circle", "Sign in with \(word)", own ? "How this account was made" : "Also signs you in")
                .swipeActions(edge: .leading) {
                    if !own {
                        Button("Take off", role: .destructive) {
                            Task { if let e = await account.removeSignIn(apple ? "apple" : "google") { self.error = e } else { HUD.show("checkmark.circle", "\(word) sign-in taken off") } }
                        }
                    }
                }
        } else if apple {
            SignInWithAppleButton(.continue) { req in
                req.requestedScopes = []
            } onCompletion: { result in
                guard case .success(let auth) = result, let cred = auth.credential as? ASAuthorizationAppleIDCredential,
                      let d = cred.identityToken, let tok = String(data: d, encoding: .utf8) else { return }
                Task { if let e = await account.addSignIn(["apple": tok]) { self.error = e } else { HUD.show("checkmark.circle", "Apple signs you in too now") } }
            }
            .signInWithAppleButtonStyle(.white)
            .frame(height: 46)
            .listRowInsets(EdgeInsets())
        } else {
            Button {
                Task {
                    do {
                        guard let t = try await GoogleSignIn.shared.idToken() else { return }
                        if let e = await account.addSignIn(["google": t]) { self.error = e } else { HUD.show("checkmark.circle", "Google signs you in too now") }
                    } catch { self.error = error.localizedDescription }
                }
            } label: {
                accountRow("g.circle", "Add Google sign-in", "Then either one gets you in")
            }
        }
    }

    private func accountRow(_ symbol: String, _ title: String, _ sub: String) -> some View {
        HStack(spacing: 12) {
            Image(systemName: symbol).font(.system(size: 17, weight: .medium)).frame(width: 30).foregroundStyle(.white)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.body).foregroundStyle(.white)
                Text(sub).font(.caption).foregroundStyle(Theme.dim).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
    }

    @AppStorage("pref.speed") private var speed = 1.0
    @AppStorage("pref.autoIntro") private var autoIntro = false
    @AppStorage("pref.autoRecap") private var autoRecap = false
    @AppStorage("moments.on") private var moments = true
    @AppStorage("subs.peek") private var subPeek = true
    @AppStorage("pref.subSize") private var subSize = "medium"
    @AppStorage("pref.subStyle") private var subStyle = "outline"
    @AppStorage("pref.clipsWifi") private var clipsWifi = false
    @State private var clipBytes = ""
    @AppStorage("pref.introSound") private var introSound = true
    @AppStorage("pref.downloadsWifi") private var downloadsWifi = true
    @AppStorage("pref.smartDownloads") private var smartDownloads = false

    /// one settings page: a grouped list with the app's switches
    private func page<C: View>(_ title: String, @ViewBuilder _ content: () -> C) -> some View {
        List { content() }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toggleStyle(SwitchToggleStyle(tint: GameTint.green))
    }

    /// you, at the top: picture, name, couch name, Pro
    private var profileCard: some View {
        HStack(spacing: 14) {
            AsyncImage(url: (crew.ownPicture ?? account.avatar).flatMap(URL.init(string:))) { $0.resizable().scaledToFill() } placeholder: {
                Circle().fill(Color(white: 0.2)).overlay(Image(systemName: "person.fill").foregroundStyle(Theme.dim))
            }
            .frame(width: 56, height: 56).clipShape(Circle())
            VStack(alignment: .leading, spacing: 3) {
                Text(account.isPerson ? (account.displayName ?? "You") : "Sign in").font(.title3.weight(.semibold)).lineLimit(1)
                Text(account.isPerson ? (Friends.shared.handle.map { "@\($0)" } ?? "Accounts and your page") : "Apple or Google")
                    .font(.subheadline).foregroundStyle(Theme.dim).lineLimit(1)
            }
            Spacer(minLength: 0)
            if account.pro { ProBadge(size: 20) }
        }
        .padding(.vertical, 4)
    }

    @ViewBuilder private var playbackPage: some View {
            Section {
                Toggle("Play the next episode automatically", isOn: $autoplayNext)
                Toggle("Keep playing in a corner when you leave", isOn: $autoPip)
                Toggle("Moments from friends", isOn: $moments)
                Picker("Speed", selection: $speed) {
                    Text("0.75×").tag(0.75)
                    Text("Normal").tag(1.0)
                    Text("1.25×").tag(1.25)
                    Text("1.5×").tag(1.5)
                    Text("2×").tag(2.0)
                }
                Picker("Back and forward jump", selection: $skip) {
                    Text("10 seconds").tag(10)
                    Text("15 seconds").tag(15)
                    Text("30 seconds").tag(30)
                }
            } header: {
                Text("While watching")
            }
            Section {
                Toggle("Skip intros", isOn: $autoIntro)
                Toggle("Skip recaps", isOn: $autoRecap)
            } header: {
                Text("Skip automatically")
            } footer: {
                Text("When a show has them marked. Off: a Skip button shows instead.")
            }
            Section {
                Picker("Highest quality", selection: $maxQuality) {
                    Text("Best available").tag("any")
                    Text("1080p").tag("1080")
                    Text("720p").tag("720")
                }
            } header: {
                Text("Quality")
            } footer: {
                Text("Lower starts faster and uses less data.")
            }
    }
    @ViewBuilder private var subsPage: some View {
            Section {
                Picker("Language", selection: $audio) {
                    ForEach(Prefs.languages, id: \.0) { Text($0.1).tag($0.0) }
                }
                Toggle("Clearer voices", isOn: $voices)
            } header: {
                Text("Audio")
            } footer: {
                Text("Clearer voices brings what people say forward, over the music and the noise. It's in the player too, under Audio.")
            }
            Section {
                Toggle("Show subtitles", isOn: $subsOn)
                Picker("Language", selection: $subs) {
                    ForEach(Prefs.languages, id: \.0) { Text($0.1).tag($0.0) }
                }
                .disabled(!subsOn)
                Picker("Size", selection: $subSize) {
                    Text("Small").tag("small")
                    Text("Medium").tag("medium")
                    Text("Large").tag("large")
                }
                .disabled(!subsOn)
                Picker("Style", selection: $subStyle) {
                    Text("Outline").tag("outline")
                    Text("Shadow").tag("shadow")
                    Text("Dark box").tag("box")
                }
                .disabled(!subsOn)
                Toggle("Show them when I skip back", isOn: $subPeek)
            } header: {
                Text("Subtitles")
            } footer: {
                Text("Applies from the next thing you play. Skipped back to catch what they said? The subtitles show until you've caught up.")
            }
    }
    @ViewBuilder private var browsePage: some View {
            Section {
                Toggle("Scene previews", isOn: $previews)
                Toggle("Subtitles on previews", isOn: $previewSubs)
                Toggle("Download scenes on Wi‑Fi only", isOn: $clipsWifi)
            } footer: {
                Text("Title pages and Clips open on a scene instead of a still (couch Pro). On mobile data with Wi‑Fi only on, scenes stream instead of being saved ahead.")
            }
            Section {
                Toggle("Opening sound", isOn: $introSound)
            } footer: {
                Text("Plays as couch opens. Silent mode turns it off, and so does music that's already playing.")
            }
    }
    @ViewBuilder private var storagePage: some View {
            Section {
                NavigationLink { DownloadsView() } label: {
                    LabeledContent("Downloads", value: ByteCountFormatter.string(fromByteCount: Downloads.shared.used, countStyle: .file))
                }
                Toggle("Download on Wi‑Fi only", isOn: $downloadsWifi)
                Toggle("Smart downloads", isOn: $smartDownloads)
            } footer: {
                Text("Smart downloads deletes an episode once you've watched it and gets the next one.")
            }
            Section {
                LabeledContent("Scenes saved", value: clipBytes)
                Button("Delete saved scenes", role: .destructive) {
                    ClipFiles.shared.clearAll()
                    clipBytes = ClipFiles.shared.sizeText()
                }
                Button(cleared ? "Cleared" : "Clear pictures and cache") {
                    URLCache.shared.removeAllCachedResponses()
                    Net.session.configuration.urlCache?.removeAllCachedResponses()
                    Pictures.clear()
                    cleared = true
                }
                .disabled(cleared)
            } footer: {
                Text("Scenes are saved ahead so they play at once. couch keeps the newest 80.")
            }
    }
    @ViewBuilder private var accountsPage: some View {
            if account.couch != nil || simkl.connected {
                TipView(SwipeToUnlinkTip()).listRowBackground(Color.clear).listRowInsets(EdgeInsets())
            }
            // one line per account: tap it to link (or, once linked, to refresh it);
            // swipe a linked one right to unlink
            Section {
                // couch account (Sign in with Apple)
                if let c = account.couch {
                    Button { naming = true } label: {
                        accountRow(c.id.hasPrefix("go-") ? "g.circle" : "apple.logo", c.name, c.handle.map { "@\($0)" } ?? "Tap to pick a couch name")
                    }
                    .swipeActions(edge: .leading) {
                        Button("Sign out") { Task { await account.signOutCouch() } }.tint(.gray)
                    }
                } else {
                    SignInWithAppleButton(.signIn) { req in
                        req.requestedScopes = [.fullName]
                    } onCompletion: { result in
                        switch result {
                        case .success(let auth):
                            guard let cred = auth.credential as? ASAuthorizationAppleIDCredential else { return }
                            Task {
                                do {
                                    try await account.signInApple(cred)
                                    await Friends.shared.refresh(force: true)
                                    if Friends.shared.handle == nil { naming = true }
                                } catch { self.error = error.localizedDescription }
                            }
                        case .failure(let e):
                            if (e as? ASAuthorizationError)?.code != .canceled { self.error = e.localizedDescription }
                        }
                    }
                    .signInWithAppleButtonStyle(.white)
                    .frame(height: 46)
                    .listRowInsets(EdgeInsets())
                    GoogleButton(height: 46, radius: 0) { if Friends.shared.handle == nil { naming = true } }
                        .listRowInsets(EdgeInsets())
                }

                // the other way in: Apple and Google on the same account (either one signs you in)
                if account.couch != nil {
                    signInRow(apple: true)
                    signInRow(apple: false)
                }
                // couch's owner: who's in, Pro, the source
                if account.owner {
                    Link(destination: Account.shared.dashboardURL) {
                        accountRow("person.badge.key", "Dashboard", "Who asked to come in, who's in, Pro")
                    }
                }

                // Simkl
                if simkl.connected {
                    Button {
                        if simkl.needsReconnect {
                            linking = true
                            Task {
                                do { try await simkl.connect() } catch { self.error = error.localizedDescription }
                                linking = false
                            }
                        } else {
                            Task { await simkl.sync() }
                        }
                    } label: {
                        HStack {
                            accountRow("list.star", simkl.name.map { "Simkl · \($0)" } ?? "Simkl",
                                       simkl.needsReconnect ? "Tap to link again" : simkl.waiting > 0 ? "\(simkl.waiting) change\(simkl.waiting == 1 ? "" : "s") waiting · tap to sync" : "Linked · tap to sync")
                            if simkl.syncing || linking { ProgressView() } else {
                                Image(systemName: simkl.needsReconnect ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                                    .foregroundStyle(simkl.needsReconnect ? GameTint.gold : GameTint.green)
                            }
                        }
                    }
                    .disabled(simkl.syncing || linking)
                    .swipeActions(edge: .leading) {
                        Button("Unlink", role: .destructive) { simkl.disconnect() }
                    }
                } else {
                    Button {
                        linking = true
                        Task {
                            do { try await simkl.connect() } catch {
                                if (error as? ASWebAuthenticationSessionError)?.code != .canceledLogin { self.error = error.localizedDescription }
                            }
                            linking = false
                        }
                    } label: {
                        HStack {
                            accountRow("list.star", "Link Simkl", "Keeps your watchlist and history in step everywhere")
                            if linking { ProgressView() }
                        }
                    }
                    .disabled(linking)
                }
            } header: {
                Text("Accounts")
            } footer: {
                Text("All optional. Swipe a linked account to the right to unlink it.")
            }

            if account.couch != nil {
                Section {
                    Button("Delete my couch account", role: .destructive) { deleting = true }
                }
            }
    }
    @ViewBuilder private var privacyPage: some View {
            // what others see of you
            if account.isPerson {
                Section("Your page") {
                    // your profile picture: your own, or the one from signing in
                    HStack(spacing: 12) {
                        AsyncImage(url: (crew.ownPicture ?? account.avatar).flatMap(URL.init(string:))) { $0.resizable().scaledToFill() } placeholder: { Color(white: 0.2) }
                            .frame(width: 44, height: 44).clipShape(Circle())
                        VStack(alignment: .leading, spacing: 1) {
                            Text("Profile picture").foregroundStyle(.white)
                            Text(crew.ownPicture != nil ? "Your own. Friends and the crew see it" : "Pick your own any time").font(.caption).foregroundStyle(Theme.dim)
                        }
                        Spacer()
                        if picBusy { ProgressView() } else {
                            PhotosPicker(selection: $picItem, matching: .images) { Text("Change") }
                        }
                    }
                    .swipeActions(edge: .leading) {
                        if crew.ownPicture != nil {
                            Button("Remove") {
                                Task { picBusy = true; let ok = await crew.setPicture(nil); picBusy = false; HUD.show(ok ? "person.crop.circle" : "wifi.slash", ok ? "Back to your sign-in picture" : "couldn't change it") }
                            }.tint(.gray)
                        }
                    }
                    .onChange(of: picItem) { _, item in
                        guard let item else { return }
                        Task {
                            picBusy = true
                            defer { picBusy = false; picItem = nil }
                            guard let d = try? await item.loadTransferable(type: Data.self), let img = UIImage(data: d) else { HUD.show("exclamationmark.triangle", "couldn't read that picture"); return }
                            let ok = await crew.setPicture(img)
                            HUD.show(ok ? "checkmark.circle" : "wifi.slash", ok ? "Picture changed" : "couldn't upload it")
                        }
                    }
                    // one choice instead of two switches that read the same
                    Picker(selection: Binding(
                        get: { !Crew.shared.share ? 2 : Crew.shared.gatekeeper ? 1 : 0 },
                        set: { v in Crew.shared.share = v != 2; Crew.shared.gatekeeper = v == 1 }
                    )) {
                        Text("What I'm watching").tag(0)
                        Text("Just that I'm on").tag(1)
                        Text("Nothing").tag(2)
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Friends see")
                            Text("only people you've added").font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
            }

            if !account.isPerson {
                Section {
                    Text("Sign in with Apple or Google to have a page and friends.").foregroundStyle(Theme.dim)
                }
            }
    }
    @ViewBuilder private var notesPage: some View {
            if account.isPerson {
                Section {
                    if notes.allowed == false {
                        Button("Notifications are off for couch. Turn them on…") {
                            if let u = URL(string: UIApplication.openNotificationSettingsURLString) { UIApplication.shared.open(u) }
                        }
                    } else {
                        Toggle("Friend requests", isOn: Binding(get: { notes.on(.friends) }, set: { notes.set(.friends, $0) }))
                        if account.crew {
                            Toggle("Watch parties", isOn: Binding(get: { notes.on(.parties) }, set: { notes.set(.parties, $0) }))
                        }
                        Toggle("A friend starts watching", isOn: Binding(get: { notes.on(.watching) }, set: { notes.set(.watching, $0) }))
                        Toggle("Friends' game scores", isOn: Binding(get: { notes.on(.game) }, set: { notes.set(.game, $0) }))
                        Toggle("New episodes", isOn: Binding(get: { notes.episodes }, set: { v in
                            notes.episodes = v
                            if v { Task { await notes.ask() } }
                        }))
                    }
                } header: {
                    Text("Notifications")
                } footer: {
                    Text("A friend starts watching: only for the people whose bell you switched on (the bell at the top of their page). New episodes: for shows on My List or that you're in the middle of.")
                }
            }

    }
    @ViewBuilder private var iconPage: some View {
            Section {
                // a grid, all of them at once
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12), count: 4), spacing: 18) {
                    ForEach(AppIcons.shown(icon), id: \.name) { i in
                        Button {
                            let want = i.asset
                            guard want != icon else { return }
                            UIApplication.shared.setAlternateIconName(want) { err in
                                Task { @MainActor in if err == nil { icon = want } else { HUD.show("exclamationmark.triangle", "couldn't change the icon") } }
                            }
                        } label: {
                            VStack(spacing: 7) {
                                Image(i.preview).resizable().aspectRatio(1, contentMode: .fit)
                                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                                    .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(.white.opacity(i.asset == icon ? 0.95 : 0.12), lineWidth: i.asset == icon ? 2.5 : 1))
                                Text(i.name).font(.caption).foregroundStyle(i.asset == icon ? .primary : .secondary)
                            }
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("\(i.name) icon")
                        .accessibilityAddTraits(i.asset == icon ? .isSelected : [])
                    }
                }
                .padding(.vertical, 8)
            }

    }
    @ViewBuilder private var aboutPage: some View {
            Section {
                Button {
                    router.settings = false
                    Task { try? await Task.sleep(for: .milliseconds(400)); UserDefaults.standard.set(false, forKey: "welcome.toured") }
                } label: { Label("Show the tour again", systemImage: "sparkles") }
                Link(destination: URL(string: "\(crewURL)/privacy")!) { Label("Privacy Policy", systemImage: "hand.raised") }
                Link(destination: URL(string: "\(crewURL)/terms")!) { Label("Terms", systemImage: "doc.text") }
                LabeledContent("Version", value: Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
                // widgets and the Lock Screen card read what the app saves in a shared folder
                LabeledContent("Widgets", value: FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: Shared.group) != nil ? "connected" : "not connected")
            }
            Section {
                Toggle(isOn: Binding(get: { showTouches }, set: { showTouches = $0; TouchDebug.on = $0 })) {
                    Label("Show touches", systemImage: "hand.tap")
                }
            } header: {
                Text("Debug")
            } footer: {
                Text("Draws every tap, hold and swipe on screen, so they show up in screen recordings.")
            }    }

    var body: some View {
        List {
            // you
            Section {
                NavigationLink { page("Account") { accountsPage } } label: { profileCard }
            }
            Section("Watching") {
                NavigationLink { page("Playback") { playbackPage } } label: {
                    SettingRow(title: "Playback", symbol: "play.fill", tint: GameTint.flame, value: speed == 1 ? nil : String(format: "%g×", speed))
                }
                NavigationLink { page("Subtitles & Audio") { subsPage } } label: {
                    SettingRow(title: "Subtitles & Audio", symbol: "captions.bubble.fill", tint: GameTint.violet, value: subsOn ? nil : "Subtitles off")
                }
                NavigationLink { SourcesView() } label: {
                    SettingRow(title: "Sources", symbol: "server.rack", tint: GameTint.green, value: sources.list.isEmpty ? "None" : "\(sources.active.count)")
                }
            }
            Section("You and friends") {
                NavigationLink { page("Privacy") { privacyPage } } label: {
                    SettingRow(title: "Privacy", symbol: "hand.raised.fill", tint: Color(white: 0.45), value: !Crew.shared.share ? "Hidden" : Crew.shared.gatekeeper ? "Just that I'm on" : nil)
                }
                NavigationLink { page("Notifications") { notesPage } } label: {
                    SettingRow(title: "Notifications", symbol: "bell.badge.fill", tint: Color(red: 0.95, green: 0.32, blue: 0.3), value: nil)
                }
                NavigationLink { page("Browsing") { browsePage } } label: {
                    SettingRow(title: "Browsing", symbol: "sparkles.tv.fill", tint: GameTint.gold, value: previews ? nil : "Previews off")
                }
            }
            Section("App") {
                NavigationLink { page("App Icon") { iconPage } } label: {
                    SettingRow(title: "App Icon", symbol: "app.badge.fill", tint: Color(red: 0.25, green: 0.55, blue: 1), value: AppIcons.shown(icon).first { $0.asset == icon }?.name)
                }
                NavigationLink { page("Storage") { storagePage } } label: {
                    SettingRow(title: "Storage", symbol: "internaldrive.fill", tint: Color(white: 0.45), value: clipBytes)
                }
                Button { router.paywall = true } label: {
                    SettingRow(title: "couch Pro", symbol: "checkmark.seal.fill", tint: GameTint.gold, value: account.pro ? "On" : "Get it")
                }
                .buttonStyle(.plain)
                NavigationLink { page("About") { aboutPage } } label: {
                    SettingRow(title: "About", symbol: "info.circle.fill", tint: Color(white: 0.45), value: Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String)
                }
            }
        }
        .onAppear { clipBytes = ClipFiles.shared.sizeText() }
        .navigationTitle("Settings")
        // (the app's tint is white: a white switch on white hides its knob)
        .toggleStyle(SwitchToggleStyle(tint: GameTint.green))
        .sheet(isPresented: $naming) { NameSheet().task { await Friends.shared.refresh(force: true) } }
        .confirmationDialog("Delete your couch account?", isPresented: $deleting, titleVisibility: .visible) {
            Button("Delete account", role: .destructive) {
                Task { if !(await account.deleteAccount()) { self.error = "couldn't reach the couch server. Nothing was deleted." } }
            }
        } message: {
            Text("Your name, couch name and friends are removed for good. Pro and your library on this device stay.")
        }
        .alert("Sign-in", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(error ?? "")
        }
    }
}


/// Your sources: add a server by its address, reorder (top = preferred), switch off, remove.
struct SourcesView: View {
    @State private var sources = Sources.shared
    @State private var adding = false
    @State private var link = ""
    @State private var busy = false
    @State private var error: String?
    /// couch's owner: can make a source the one everyone who's let in gets
    private var owner: Bool { Account.shared.owner }

    /// is this link one of the sources already here?
    private func have(_ link: String) -> Bool {
        let k = Self.key(link)
        return sources.list.contains { Self.key($0.base) == k }
    }
    /// couch's own source (with this person's key): not shown, not shared
    static func ours(_ s: Source) -> Bool { s.base.contains("midnite.club/s/") || (s.base.contains("midnite.club") && s.base.hasSuffix("/demo")) }
    static func key(_ link: String) -> String {
        link.lowercased().replacingOccurrences(of: "stremio://", with: "https://").replacingOccurrences(of: "/manifest.json", with: "").trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    }

    /// a midnite.club link that opens couch and offers this source (sent from the share sheet)
    private func share(_ s: Source) {
        Task {
            let r = await Self.api("POST", "/v1/me/share-source", ["link": s.base + "/manifest.json"])
            guard let u = (r["url"] as? String).flatMap(URL.init(string:)) else {
                HUD.show("exclamationmark.triangle.fill", (r["error"] as? String) ?? "Sign in to share")
                return
            }
            let sheet = UIActivityViewController(activityItems: ["Add my source to couch: tap this on your iPhone", u], applicationActivities: nil)
            var top = Screen.window?.rootViewController
            while let p = top?.presentedViewController { top = p }
            sheet.popoverPresentationController?.sourceView = top?.view
            top?.present(sheet, animated: true)
        }
    }

    static func api(_ method: String, _ path: String, _ body: [String: Any]? = nil) async -> [String: Any] {
        guard Account.shared.isPerson, let tok = await Account.shared.token() else { return [:] }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, _) = try? await Net.session.data(for: r) else { return [:] }
        return ((try? JSONSerialization.jsonObject(with: d)) as? [String: Any]) ?? [:]
    }

    var body: some View {
        List {
            Section {
                ForEach(sources.list) { s in
                    Toggle(isOn: Binding(get: { s.on }, set: { _ in sources.toggle(s) })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(s.name).font(.headline)
                            Text(Self.ours(s) ? "couch's source, yours alone" : s.host).font(.caption).foregroundStyle(Theme.dim)
                        }
                    }
                    .contextMenu {
                        if !Self.ours(s) { Button { share(s) } label: { Label("Share with a friend", systemImage: "square.and.arrow.up") } }
                        if owner, !Self.ours(s) {
                            Button {
                                Task {
                                    let r = await Self.api("POST", "/v1/admin/source", ["link": s.base + "/manifest.json"])
                                    HUD.show(r["ok"] as? Bool == true ? "checkmark.circle.fill" : "exclamationmark.triangle.fill",
                                             r["ok"] as? Bool == true ? "Everyone you let in gets this one now" : (r["error"] as? String ?? "couldn't set that"))
                                }
                            } label: { Label("Give it to everyone you let in", systemImage: "star") }
                        }
                    }
                    .swipeActions(edge: .leading) {
                        if !Self.ours(s) { Button { share(s) } label: { Label("Share", systemImage: "square.and.arrow.up") }.tint(.blue) }
                    }
                }
                .onDelete { idx in idx.map { sources.list[$0] }.forEach(sources.remove) }
                .onMove(perform: sources.move)
            } footer: {
                Text(sources.list.isEmpty
                     ? "Add the address of your own media server or addon. couch asks it for streams when you press Play."
                     : "Play uses the first source that has the title. Drag to reorder. Swipe right on one to send it to a friend.")
            }
            if owner {
                Section {
                    Link(destination: Account.shared.dashboardURL) { Label("Dashboard", systemImage: "person.badge.key") }
                    NavigationLink { TestFlightRequests() } label: { Label("iPhone requests", systemImage: "envelope") }
                } header: {
                    Text("Owner")
                } footer: {
                    Text("Hold a source and pick \"Give it to everyone you let in\". They get it through couch with their own key, so taking someone's access away cuts them off.")
                }
            }
            Section {
                Button { adding = true } label: { Label("Add a source", systemImage: "plus") }
            }
        }
        .navigationTitle("Sources")
        .toggleStyle(SwitchToggleStyle(tint: GameTint.green))
        .toolbar { if !sources.list.isEmpty { EditButton() } }
        .alert("Add a source", isPresented: $adding) {
            TextField("https://…", text: $link)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
            Button("Add") {
                let l = link
                link = ""
                busy = true
                Task {
                    do { _ = try await sources.add(l) } catch { self.error = error.localizedDescription }
                    busy = false
                }
            }
            Button("Cancel", role: .cancel) { link = "" }
        } message: {
            Text("Paste the server's address (its manifest link works too).")
        }
        .alert("Couldn't add it", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(error ?? "")
        }
        .overlay { if busy { ProgressView().padding(20).background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 14)) } }
    }
}


/// The icons to choose from (nil = the one the app comes with).
enum AppIcons {
    static let all: [(name: String, asset: String?, preview: String)] = [
        ("Classic", nil, "IconPreviewDefault"),
        ("Midnight", "IconMidnight", "IconPreviewMidnight"),
        ("Velvet", "IconVelvet", "IconPreviewVelvet"),
        ("Sunset", "IconSunset", "IconPreviewSunset"),
        ("Paper", "IconPaper", "IconPreviewPaper"),
        ("Chrome", "IconChrome", "IconPreviewChrome"),
        ("Popcorn", "IconPopcorn", "IconPreviewPopcorn"),
        ("Meadow", "IconMeadow", "IconPreviewMeadow"),
    ]
    /// (the one in the Santa hat is only here while it's Christmas, or while it's the one you have)
    @MainActor static func shown(_ now: String?) -> [(name: String, asset: String?, preview: String)] {
        Season.christmas || now == Season.icon ? all + [("Christmas", Season.icon, "IconPreviewChristmas")] : all
    }
}

/// The server's owner: who asked for the iPhone app on the install page, oldest first.
struct TestFlightRequests: View {
    struct Req: Identifiable { let email: String; let at: Date; let invited: Date?; var id: String { email } }
    @State private var list: [Req] = []
    @State private var loading = true
    @State private var inviting = false

    var body: some View {
        List {
            if loading { ProgressView().frame(maxWidth: .infinity) }
            else if list.isEmpty { Text("Nobody has asked yet.").foregroundStyle(Theme.dim) }
            Section {
                ForEach(list) { r in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(r.email).textSelection(.enabled)
                            Text(r.at, style: .date).font(.caption).foregroundStyle(Theme.dim)
                        }
                        Spacer()
                        Text(r.invited == nil ? "waiting" : "invited")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(r.invited == nil ? GameTint.gold : GameTint.green)
                    }
                    .contextMenu { Button { UIPasteboard.general.string = r.email } label: { Label("Copy", systemImage: "doc.on.doc") } }
                }
            } footer: {
                if !list.isEmpty { Text("\(list.filter { $0.invited == nil }.count) waiting · \(list.count) in all") }
            }
        }
        .navigationTitle("iPhone requests")
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button { UIPasteboard.general.string = list.map(\.email).joined(separator: ", "); HUD.show("checkmark.circle.fill", "Copied \(list.count) emails") } label: { Image(systemName: "doc.on.doc") }
                    .disabled(list.isEmpty)
                Button(inviting ? "Inviting…" : "Invite all") {
                    inviting = true
                    Task {
                        let r = await SourcesView.api("POST", "/v1/me/ios-invite-all")
                        inviting = false
                        if let e = r["error"] as? String { HUD.show("exclamationmark.triangle.fill", e) }
                        else { HUD.show("checkmark.circle.fill", "Sent \((r["sent"] as? Int) ?? 0) to TestFlight"); await load() }
                    }
                }
                .disabled(inviting || !list.contains { $0.invited == nil })
            }
        }
        .task { await load() }
        .refreshable { await load() }
    }

    func load() async {
        let r = await SourcesView.api("GET", "/v1/me/ios-requests")
        let rows = (r["requests"] as? [[String: Any]]) ?? []
        list = rows.compactMap { d in
            guard let e = d["email"] as? String else { return nil }
            let at = Date(timeIntervalSince1970: ((d["at"] as? Double) ?? 0) / 1000)
            let inv = (d["invited"] as? Double).map { Date(timeIntervalSince1970: $0 / 1000) }
            return Req(email: e, at: at, invited: inv)
        }
        loading = false
    }
}

/// A row on the Settings front page: a coloured tile, the name, and what it's set to.
struct SettingRow: View {
    let title: String
    let symbol: String
    let tint: Color
    var value: String?
    var body: some View {
        HStack(spacing: 13) {
            Image(systemName: symbol)
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 30, height: 30)
                .background(tint, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            Text(title).foregroundStyle(.white)
            Spacer(minLength: 8)
            if let value { Text(value).foregroundStyle(Theme.dim).lineLimit(1) }
        }
        .contentShape(Rectangle())
    }
}
