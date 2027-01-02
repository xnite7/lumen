# midnite™ couch: read this first

A streaming app by midnite (Sultan). iPhone, Windows, Mac, plus the server and
site at https://midnite.club. More than one AI works in this repo, so keep to
the branch rules below.

## Where things are

| Folder | What |
|---|---|
| `desktop/` | Windows and Mac app: Rust + GPUI (Zed's official release only, the tag in `desktop/Cargo.toml`) |
| `desktop/cinema/` | The Theatre: the walk-in cinema (Windows only, OpenGL ES on ANGLE). Its page in couch is `desktop/src/views/cinema.rs`, the way in is on the Me page; `gpui.yml` packs its files beside the app |
| `src-tauri/` | The Rust engine the desktop app uses (playback, sign-in, sources, together). The Tauri/Svelte app around it (`src/`) is the old one |
| `ios/Couch/` | iPhone app: SwiftUI, project made by XcodeGen (`ios/project.yml`) |
| `worker/` | Server and website: Cloudflare Worker + one Durable Object (`Crew` in `src/index.ts`) |


## Branches: pushing some of these goes LIVE

| Branch | What a push does |
|---|---|
| `next` | Nothing. **Work here** (or on your own branch from it) |
| `main` | Deploys the server and site |
| `gpui` | Updates everyone's Windows app |
| `mac` | Updates everyone's Mac app |
| `testflight` | Sends an iPhone build to TestFlight |
| `ios-native` | iPhone compile check only (uses paid Mac minutes) |
| `ios-look` | Opens the iPhone app on a simulator and keeps pictures on the run's page (`ios-look.yml` says which pages: change it for yours). Sends it to nobody |
| `pc-test` | Makes a test copy for Windows, as a download on the run's page. Sends it to nobody |
| `mac-test` | Builds and opens the Mac app on GitHub's Mac, keeps pictures on the run's page. Sends it to nobody |
| `gift` | Draws the Christmas intro (`scripts/gift`) on GitHub's computers, as downloads on the run's page. Sends it to nobody |
| `cinema-files` | Nothing. Holds `cinema.pack` and the scripts that made it. Never merge it |

Never push to `main`, `gpui`, `mac` or `testflight` unless Sultan says so in
that moment. His words: **"push to main"** = server and site, **"ship"** =
TestFlight, **"roll out"** = Windows and Mac. One yes covers one push.
`main` holds different history: copy only the changed `worker/` files onto it,
never merge `next` into it.

**Signing in on a computer** needs `GOOGLE_WEB_CLIENT_ID` (`worker/wrangler.toml`, public) and/or
`APPLE_SERVICES_ID` on the server; `/config` says which are ready and only those show. With neither,
nobody new can sign in on Windows or Mac. Computers signed in from before
(`couch_auth::earlier`) stay in as they are; when those people sign in with Apple or Google, the old
sign-in moves into their account.

**What follows people between devices** (`/v1/me/lib`): one record per title, plus `list:`, `clip:` and
`hist:` records. The iPhone's side is `LibrarySync.swift` and `SyncExtras.swift`, the computer's
`crew::sync_library` and `src-tauri/src/extras.rs`. Same shapes on both sides: change them together.

**Newer parts, and where they are** (computer / iPhone / server)

| What | Where |
|---|---|
| Moments: an emoji or a few words left at a second of a film, for friends who get there later | `views/moments.rs` / `Services/Moments.swift` / `src/moments.ts` (`/v1/moments`) |
| Pick Together: everyone swipes the same stack, what you all want comes up | `views/pick.rs` / `Views/Library/PickTogether.swift` / `src/match.ts` (`/v1/match`), link `couch://match/<id>` |
| Where were we: the last few episodes, after two weeks away | `views/recap.rs` / `Views/Detail/Recap.swift` / nothing (same rules on both) |
| Filler guide for long anime | `views/filler.rs` / `Services/Fillers.swift` / `src/fillers.ts` (`/fillers`), made by `scripts/fillers.py` from SkipTheFiller's open list (CC BY 4.0: keep the credit on screen) |
| A scene after the credits | `views/after.rs` / `extras.stay` / TMDB's keywords in `src/extras.ts` |
| A second language of subtitles | `playback.rs` `sub2` / `pickSecond` in the player / nothing |
| The Theatre with friends in it | `desktop/src/theatre.rs`, `views/cinema.rs` (`impl CinemaPage` "Friends"), `cinema/src/pals.rs` + `tags.rs` / `TheatreCard` says who's in there, that's all / `src/theatre.ts` (`/v1/theatre`, `/v1/theatre/ws`, `/v1/theatre/ask`) |
| Addon names and adverts in subtitles, left out | `src-tauri/src/player/subads.rs` / `Player/SubtitleAds.swift`, the same list / nothing. Read its notes before adding a rule: the wrong kind stops the film on Windows |
| Subtitles from your source, next to the film's own (fetched and read first: the ones with nothing in them stay off the list) | `add_subtitles` in `src-tauri/src/player/mod.rs`, `worth_it` in `subads.rs` / `Services/AddonSubs.swift`, `findSubs` in the player / nothing |
| Clearer voices | `voices` in `src-tauri/src/player/headphones.rs` / `voices` in `CouchMPVPlayer.swift` (its engine has fewer filters: `pan`, `equalizer`, `volume`, no limiter) / nothing |
| A source's "not ready" clip isn't the film: the next copy instead | `is_a_card` in `playback.rs` / `card` in `CouchMPVPlayer.swift`, the same rule / nothing |
| Lights follow the film (SteelSeries, Razer, Corsair, Philips Hue) | `src-tauri/lights` (a crate of its own: the picture, what the room should look like, one file for each maker), `src-tauri/src/lights.rs` (when), `src-tauri/src/hue`, Settings → Lights / not there / nothing |
| Sharper picture, the player in numbers (N) and its keys (?) | `player/sharp.glsl`, `views/numbers.rs` / not there |

**Christmas** (15 December to 2 January, by the person's own clock; `desktop/src/season.rs` and `ios/Couch/Services/Season.swift`, keep
the days the same): a gift opens at the start, a glass bauble with couch printed on it is pulled out by its thread and flies to the top left, where it stays, hanging from the window's edge in the mark's place and swinging when it's touched (`season::dangling`), a few flakes of snow at the very top of Home, and the icon
wears a Santa hat. The gift is a film drawn by `scripts/gift` (Blender: `scene.py`, `move.py`; `hat.py` paints the icon, flat, `winicons.py` its
sizes, `sound.py` the sound (a real box, lid and paper from `foley/`, then Jingle Bells' first three notes on real sleigh bells and a vwoom as it flies: his words, no made-up chimes), `pack.py` makes the files the apps carry, `hang.py` the hanging one). Sultan doesn't want couch's mark in 3D or with a black outline. The iPhone's icon changes by itself (iOS says so in a note); on a computer the window's does, and what's on the desktop
only with a build made in those days (`scripts/dress.sh`), so **after 2 January it needs a roll out to go back**. `COUCH_SEASON=christmas` or `none` tries it
in the test copy, `COUCH_CINEMA_CRAWL=intro` shows the start.

**Lights** (off until it's switched on in Settings): thirty times a second the film's own part of the window is shrunk on the graphics card
(Desktop Duplication; GDI where there's none), made into 16 x 9 patches, and every light takes the patch it sits nearest to (`Spot`). Cuts are
instant, drifts are slow, dark stays dark, strobes are held down (photosensitive people: keep it), a pause is lamp light, the credits come up slowly.
If another window covers the film, the lights leave it alone. Each maker is on its own thread, so a slow one never holds up a film. At the end, and when
couch is closed in the middle, everything gets its own colours back (`Room::leave`). Corsair needs their library beside `couch.exe`
(`scripts/fetch-icue.ps1`). Windows only so far: on a Mac there's no reading the picture yet, so Hue can only dim.
To try it with none of them: `node scripts/lights-friend.mjs told.txt` is a pretend SteelSeries, Razer and Hue bridge (its top says how), and
`cargo run --example room` in the crate turns a film's frames into what every light would show. `lights` as the first line of `scripts/pc-look.txt` does it on GitHub's Windows.

**Pictures on the computer** go through `ui::img` (never `gpui::img`): it keeps 240 MB of them and lets the
longest unseen go. Anything from the web that's shown small goes through `net::fit` first (four hundred channel
logos at full size once took 4 GB).

## Run and check

**Windows app** (needs Rust, Visual Studio C++ build tools, Git Bash)
```
bash scripts/fetch-zed.sh          # once: GPUI's source
pwsh scripts/fetch-mpv.ps1         # once: libmpv
cd desktop && cargo build --release
copy ..\src-tauri\mpv\libmpv-2.dll target\release\
target\release\couch.exe
```
Quick check: `cargo check` in `desktop/`. The full packaging steps are in
`.github/workflows/gpui.yml`.

**The Theatre** (never "The midnite") needs a `cinema` folder beside `couch.exe`: `cinema.pack` (from the `cinema-files`
branch), `libEGL.dll` and `libGLESv2.dll` (ANGLE; `pc-test.yml` shows where from). What's in it:
`scene` the building, `visit` walking about (out of his own eyes from the door on; in your seat the film holds the view; what you
can do is what you're looking at, `things()`), `show` the programme and every screen that shows it (the ticket machines, the big one in the
lobby, the poster frames, the signs over the doors), `crowd` everyone in there, you too, `doll` and `sack` the stuffed people and how
they move, `corn` the popcorn and `snacks` the rest of the counter, `toss` popcorn that's been thrown, `held` what's in his hand, `cat` the cat,
`arcade` Kernel Panic (the machine by the doors), `stubs` the board of ticket stubs, `xmas` the felt tree, `dress` the craft table, `run` the thread it lives on.
The building: a lobby with a fire, a hall with four screens, restrooms (a mirror you can see yourself in), and the screen room: small, five
armchairs across and four rows (`show::ACROSS`, `DEEP`), in at floor level with a wall on your right, round the end of it by the screen, up the
stairs on either side. Dim and cosy everywhere, before the film too: lamps with pleated shades, never bright ceilings. It should look like an
old theatre and work like a new one: wood, velvet and brass, but every screen, sign, till and ticket machine is modern (Inter, dark, no chalk or letterboard).
**What there is to do** besides a film: Q wave, C clap, X dance, G throw popcorn (people throw it back), E high five, P a photo (Pictures\The Theatre, and copied),
F eat (with none of your own, in your seat: your hand's in the popcorn of whoever's next to you), T say, V talk, stroke the cat (where it is goes by the clock,
`sack::CLOCK`, so everyone sees it in the same place; so do the beat they dance to and the weather), Kernel Panic (a minute; best scores on the server as `kp:<id>`, seen by
friends only), the board by the doors (`cinema_stubs`), and asking a friend along: from the menu, `POST /v1/theatre/ask`, they get it in `/v1/inbox` as `theatre`, the
golden ticket lands on their screen (`parties.rs` `come`) and "I'm In" walks them in. Outside it snows while the tree's up (`season::christmas()`), otherwise it rains
about one night in three. Black cloth frames a film that isn't the screen's shape (`Look.mask`).
**Before changing how things move, let the robot at it**: `SOAK=30 SEED=1 cinema-visit F out.rgb out.wav 320 180 30 none.mp4 none.json posters` (`soak` in `bin/visit.rs`; F has
`cinema.pack`) presses everything for half an hour of its time in under a minute, with friends who do too. It's there because popcorn hitting the tree once froze the
game. A frame that falls over is skipped and written to crash.log, never the end of a film.
Numbers in `visit.rs` (`WALLS`, `BENCHES`, `DOORS`...) are the building's: change one with the other. Its tests walk to every seat.
The game's own words (prompts, its menu) are handwriting (Gochi Hand) on cardboard and paper scraps, never the app's own menus.
`cinema-shot`, `cinema-visit` and `cinema-dress` draw it to files with no window (Linux too).
What's on before the film (`reel-*.mp4`) is on the `cinema-files` branch, which is public. The drink ad has lx0's face in it and he's fine with that
(Sultan, 26 December); anyone else's face needs their own yes first, and nothing of lx0 beyond that ad. No made-up voice reads out the rules or "Enjoy the movie": they're words on
the screen (Sultan, 26 December). The app takes every one of them, in order; `reel-3-this` and `reel-3-that` share a number, so there's one a showing and they take turns.
**Friends in there:** one WebSocket each to the server, which passes on where people are (8 times a second, only while a friend's there to see it),
what they say (T), their waves (Q) and voices (hold V), and only between people who've added each other. A friend at a film: it's on your programme
in the same screen, their name on it, their seat taken. A film they're at with somebody you haven't added isn't told to you; you'd get a showing of your own.
A showing goes by the server's clock (`show`: when the lights went down, `film`: when its first second was), nobody hosts it: it starts when somebody's
ready and everyone in the room has it (or after 10 s), players are nudged into step (`theatre::fix`), a pause is for everyone. Alone, your player is the clock.
Not sharing what you watch (or gatekeeper mode), or "friends can find you: off" in its menu: you're in there by yourself.
`scripts/theatre-friend.mjs` is a pretend friend on a real server of its own; `pc-look.ps1` starts it for the Windows test (`COUCH_THEATRE_URL`, test copy only).
What he holds is on a spring in his hand (`held.rs`): the hand and the thing always move together.
Walk out of a film and it goes on without you (heard through the wall); leave The Theatre and the ticket's good for half a day, from
where you were (`Kept` in `views/cinema.rs`). A click does what's in front of him or eats popcorn, never puts it back or gets him up.

**Looking at the desktop app without Windows**: `cargo build --features trial` also runs on Linux
(Xvfb, `libxkbcommon-x11`), with `COUCH_CINEMA_CRAWL=home COUCH_TEST_DATA=scripts/pc-look.json` for
made-up friends and lists (`=menu` shows The Theatre's menu, `=couch:<page>` opens a page, such as
`couch:me`, `couch:pick:demo12345` or `couch:detail:movie:tt1160419`, and `=player` a pretend player).
No video plays there. On the iPhone, `-pretend` uses the same made-up friends (test builds only).

**A test copy** is `--features trial`: own folder (`com.midnite.couch.test`), no updates, no sign-in
page (it reads the installed couch's sign-in and never writes there), the cinema on the Me page, and keeps
`test log.txt` beside itself. `scripts/pc-look.ps1` opens it on GitHub's Windows computer and takes
pictures; `[look]` in the commit's message does only that, with the last build.

**Server**: `cd worker && npm install && npm run check && npm test`. The tests
run the real server locally, and again before every deploy. Add one for any bug
you fix there.

**iPhone**: builds only on GitHub's Macs (Xcode 27, slow and strict: split big
view expressions into smaller properties). A push only builds if something in
`ios/` changed.

Say what you actually ran and what you couldn't. "It compiles" isn't "it works".

## Rules that don't bend

- **Privacy:** nobody sees anyone, or what they watch, until they've added each
  other. That covers presence, joining, notifications, game boards, reviews and
  pages. Watching with someone your friend hasn't added hides it from that friend.
- **Invite only:** people sign in with Apple or Google, ask to come in, and
  Sultan approves them at midnite.club/admin. Pro is a separate switch.
- **The source link** lives only on the server. Each person gets their own key
  (`/s/<key>/`). Never put a source link in an app, a log or a commit.
- **Secrets** go in GitHub or Cloudflare secrets, added by Sultan. Never print,
  commit or ask for them in chat.
- **App Review** gets in with a code and only ever sees the demo source.
- **Discord:** only Rich Presence ("Watching X") stays. No sign-in, links or
  mentions in the apps or on couch's pages.

## How it should look and read

- No generic AI-looking UI. No capsule with a coloured dot, no neon, no wall of
  pills, no gradient-for-no-reason.
- **Show a preview and wait for a yes before committing a visual change.**
- Animations: smooth, eased, no pop or size jump at the end.
- **Nothing grows under the pointer** (it jitters). Things come up a few pixels and drop when pressed (`spring::rise`), with no shine
  on them. **A card with buttons in it doesn't move at all** (people misclick): it only lights up a little.
- No Apple emoji artwork, and don't redraw brand logos. Keep `/couch.png`.
- Words are short, plain and friendly. The apps use normal capital letters; couch's
  web pages use lowercase.
- The Windows and Mac app looks and moves like the iPhone app: black, plain white in
  three strengths, grey cards, Inter (the system font on a Mac). Everything that moves goes
  through `ui/spring.rs`; buttons and glass come from `ui/bits.rs`, cards from
  `ui/poster.rs`; a title opens out of its poster (`title_card` in `main.rs`, `ui/zoom.rs`).
- Clips: ClipCafe's API key is limited (most likely tier 1: 10 requests a minute, 10,000 requests and
  1,000 downloads a month), and the Creator plan doesn't change that. Never add a call without need;
  don't filter clips by views; `CLIP_HAND` in
  `worker/src/index.ts` is for titles whose scenes were picked by hand.
- Guess the Scene in activities: only a new best in Endless or a perfect Daily 5, and only the latest one.
- The book a title comes from (`worker/src/book.ts`): `books.txt` is the list (IMDb id, book, author, year or `+` for a
  series), `light-novels.txt` the same for anime. The server reads both from the `main` branch. A wrong or missing one is fixed by editing its line, and raising `bk2:` in `book()` so what's kept is asked again.
- Always prefetch the next thing (clips, art, the next episode).

## Talking to Sultan

Short, quick to scan, plain words. Say what's live and what isn't. If you broke
something, say so.
