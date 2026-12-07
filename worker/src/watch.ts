// midnite.club/w/<code>: a friend watches along in their browser, no app.
// The host's couch made a browser-ready stream (TorBox's streaming) and this
// page plays it in step with the host: their pauses and seeks happen here too.
export const WATCH_PAGE = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>watching on couch</title>
<link rel="icon" href="/couch.png">
<meta name="theme-color" content="#0b0b0d">
<script src="https://cdn.jsdelivr.net/npm/hls.js@1.5.17/dist/hls.min.js"></script>
<style>
  :root { color-scheme: dark; --bg:#0b0b0d; --text:#f4f1f6; --dim:rgba(244,241,246,.6); --faint:rgba(244,241,246,.12); }
  * { box-sizing: border-box; margin: 0; }
  html, body { height: 100%; background: var(--bg); color: var(--text); font-family: ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; -webkit-font-smoothing: antialiased; }
  body { display: flex; flex-direction: column; overflow: hidden; }
  .bg { position: fixed; inset: -40px; background-size: cover; background-position: center; filter: blur(40px) brightness(.35) saturate(1.2); z-index: 0; transition: opacity .8s; opacity: 0; }
  header { position: relative; z-index: 2; display: flex; align-items: center; gap: 14px; padding: 18px 24px; }
  header img { height: 34px; }
  header .t { display: flex; flex-direction: column; min-width: 0; }
  header .t b { font-size: 17px; font-weight: 800; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  header .t span { font-size: 13px; color: var(--dim); }
  .chip { margin-left: auto; display: flex; align-items: center; gap: 8px; padding: 7px 12px; border-radius: 999px; background: var(--faint); font-size: 13px; font-weight: 600; white-space: nowrap; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: #7ee08a; }
  .dot.wait { background: #f4c76a; }
  .dot.off { background: #ff6b6b; }
  main { position: relative; z-index: 1; flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; padding: 0 24px 24px; }
  .frame { position: relative; width: 100%; max-width: 1400px; max-height: 100%; aspect-ratio: 16/9; border-radius: 18px; overflow: hidden; background: #000; box-shadow: 0 30px 80px rgba(0,0,0,.6); }
  video { width: 100%; height: 100%; display: block; background: #000; }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; display: flex; align-items: center; gap: 12px; padding: 40px 16px 14px; background: linear-gradient(transparent, rgba(0,0,0,.75)); opacity: 0; transition: opacity .25s; }
  .frame:hover .bar, .bar.show { opacity: 1; }
  .bar button { all: unset; cursor: pointer; width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center; background: rgba(255,255,255,.12); }
  .bar button:hover { background: rgba(255,255,255,.22); }
  .bar input[type=range] { width: 110px; accent-color: #fff; }
  .bar .time { font-size: 13px; color: var(--dim); font-variant-numeric: tabular-nums; margin-left: 4px; }
  .bar .grow { flex: 1; }
  .track { position: absolute; left: 16px; right: 16px; bottom: 62px; height: 4px; border-radius: 2px; background: rgba(255,255,255,.18); overflow: hidden; }
  .track i { display: block; height: 100%; background: #fff; width: 0; }
  .cover { position: fixed; inset: 0; z-index: 5; display: flex; align-items: center; justify-content: center; background: rgba(8,8,10,.72); backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px); padding: 24px; }
  .card { width: 100%; max-width: 420px; padding: 30px; border-radius: 24px; background: rgba(30,30,34,.92); border: 1px solid rgba(255,255,255,.08); text-align: center; display: flex; flex-direction: column; gap: 14px; }
  .card img.logo { height: 54px; align-self: center; }
  .card h1 { font-size: 24px; font-weight: 900; }
  .card p { color: var(--dim); font-size: 15px; line-height: 1.45; }
  .card input { all: unset; padding: 14px 16px; border-radius: 14px; background: rgba(255,255,255,.08); font-size: 16px; text-align: left; }
  .card button { all: unset; cursor: pointer; padding: 15px; border-radius: 14px; background: var(--text); color: #000; font-weight: 800; font-size: 16px; }
  .card button:hover { opacity: .9; }
  .card .poster { width: 120px; aspect-ratio: 2/3; border-radius: 12px; object-fit: cover; align-self: center; box-shadow: 0 14px 40px rgba(0,0,0,.6); }
  .hide { display: none !important; }
  .note { position: absolute; top: 14px; left: 50%; transform: translateX(-50%); padding: 8px 14px; border-radius: 999px; background: rgba(0,0,0,.6); font-size: 13px; font-weight: 600; opacity: 0; transition: opacity .3s; pointer-events: none; }
  .note.on { opacity: 1; }
  @media (max-width: 640px) { header { padding: 12px 14px; } main { padding: 0 0 12px; } .frame { border-radius: 0; } .chip span.w { display: none; } }
</style>
</head>
<body>
<div class="bg" id="bg"></div>
<header>
  <img src="/couch.png" alt="couch">
  <div class="t"><b id="title">…</b><span id="sub">watching together</span></div>
  <div class="chip"><i class="dot wait" id="dot"></i><span id="state">connecting…</span></div>
</header>
<main>
  <div class="frame" id="frame">
    <video id="v" playsinline></video>
    <div class="note" id="note"></div>
    <div class="track"><i id="prog"></i></div>
    <div class="bar" id="bar">
      <button id="mute" title="Sound">🔊</button>
      <input id="vol" type="range" min="0" max="1" step="0.01" value="1">
      <span class="time" id="time">0:00</span>
      <span class="grow"></span>
      <button id="fs" title="Full screen">⛶</button>
    </div>
  </div>
</main>
<div class="cover" id="join">
  <div class="card">
    <img class="logo" src="/couch.png" alt="">
    <img class="poster hide" id="poster" alt="">
    <h1 id="jt">Join the couch</h1>
    <p id="jp">Your friend is watching. It plays here in step with them: when they pause, you pause.</p>
    <input id="name" maxlength="30" placeholder="your name" autocomplete="nickname">
    <button id="go">Join</button>
  </div>
</div>
<div class="cover hide" id="ended">
  <div class="card">
    <img class="logo" src="/couch.png" alt="">
    <h1>That's the end</h1>
    <p id="ep">The host stopped sharing. Thanks for watching together.</p>
  </div>
</div>
<script>
(() => {
  const code = location.pathname.split("/").pop();
  const $ = (id) => document.getElementById(id);
  const v = $("v");
  let tried = "", info = null, hls = null, viaProxy = false, ws = null, last = null, rtt = 0.15, joined = false, src = "";
  const fmt = (t) => { t = Math.max(0, Math.floor(t)); const h = Math.floor(t / 3600), m = Math.floor(t % 3600 / 60), s = t % 60; return (h ? h + ":" + String(m).padStart(2, "0") : m) + ":" + String(s).padStart(2, "0"); };
  const state = (cls, words) => { $("dot").className = "dot " + cls; $("state").textContent = words; };
  const note = (words) => { const n = $("note"); n.textContent = words; n.classList.add("on"); clearTimeout(note.t); note.t = setTimeout(() => n.classList.remove("on"), 2200); };
  const end = (words) => { $("ended").classList.remove("hide"); if (words) $("ep").textContent = words; try { v.pause(); } catch {} try { ws && ws.close(); } catch {} ws = null; };

  async function load() {
    const r = await fetch("/v1/w/" + code).catch(() => null);
    if (!r || !r.ok) { end("This link has ended (or the host isn't sharing right now)."); return false; }
    info = await r.json();
    $("title").textContent = info.title || "watching together";
    $("sub").textContent = "with " + info.host;
    document.title = (info.title ? info.title + " · " : "") + "couch";
    if (info.bg || info.poster) { $("bg").style.backgroundImage = "url('" + (info.bg || info.poster) + "')"; $("bg").style.opacity = 1; }
    if (info.poster) { $("poster").src = info.poster; $("poster").classList.remove("hide"); }
    $("jt").textContent = info.title ? info.title : "Join the couch";
    $("jp").textContent = info.host + " is watching. It plays here in step with them: when they pause, you pause.";
    return true;
  }

  function play(url) {
    src = url;
    if (hls) { hls.destroy(); hls = null; }
    const u = viaProxy ? "/v1/w/" + code + "/p?u=" + encodeURIComponent(url) : url;
    // a plain video file (an MP4 the host's couch picked): the browser plays it as it is
    if (!/m3u8/i.test(url)) {
      v.src = url;
      v.addEventListener("error", () => state("off", "this version won't play in a browser: ask the host for another"), { once: true });
      return;
    }
    if (window.Hls && Hls.isSupported()) {
      hls = new Hls({ maxBufferLength: 40, backBufferLength: 30 });
      hls.on(Hls.Events.ERROR, (_e, d) => {
        if (!d.fatal) return;
        // its server won't talk to this page: through couch's relay instead
        if (d.type === Hls.ErrorTypes.NETWORK_ERROR && !viaProxy) { viaProxy = true; play(src); return; }
        if (d.type === Hls.ErrorTypes.MEDIA_ERROR) { hls.recoverMediaError(); return; }
        state("off", "can't play this stream");
      });
      hls.loadSource(u);
      hls.attachMedia(v);
    } else if (v.canPlayType("application/vnd.apple.mpegurl")) {
      v.src = u;
      v.addEventListener("error", () => { if (!viaProxy) { viaProxy = true; play(src); } }, { once: true });
    } else {
      state("off", "this browser can't play it");
    }
  }

  function connect() {
    const name = ($("name").value || "a friend").trim();
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    ws = new WebSocket(proto + "//" + location.host + "/v1/w/" + code + "/ws?name=" + encodeURIComponent(name));
    ws.onopen = () => state("wait", "joined");
    ws.onmessage = async (ev) => {
      let d; try { d = JSON.parse(ev.data); } catch { return; }
      if (d.k === "pong") { rtt = Math.min(2, Math.max(0.02, (performance.now() - d.c) / 1000)); return; }
      if (d.k === "s") { last = { p: d.p, pa: d.pa, st: d.st, at: performance.now(), v: d.v, du: d.du }; if (info && d.v && info.v && d.v !== info.v && d.v !== tried) { tried = d.v; await load(); if (info) { play(info.hls); note("on to the next one"); } } return; }
      if (d.k === "web") { await load(); if (info) { play(info.hls); note("on to the next one"); } return; }
      if (d.k === "hostleft" || d.k === "bye" || d.k === "kicked") { end(d.k === "kicked" ? "The host took you off the couch." : "The host stopped. Thanks for watching together."); return; }
    };
    ws.onclose = () => { if ($("ended").classList.contains("hide")) { state("off", "reconnecting…"); setTimeout(() => joined && connect(), 2500); } };
  }

  // keep in step: the host's spot by now, give or take the line's delay
  setInterval(() => {
    if (ws && ws.readyState === 1) ws.send(JSON.stringify({ k: "ping", c: performance.now() }));
  }, 5000);
  setInterval(() => {
    if (!last || !joined || !v.duration) return;
    const target = last.p + (last.pa || last.st ? 0 : (performance.now() - last.at) / 1000 + rtt / 2);
    if (last.pa && !v.paused) { v.pause(); note("paused by the host"); }
    if (!last.pa && !last.st && v.paused) { v.play().catch(() => {}); }
    const drift = v.currentTime - target;
    if (Math.abs(drift) > 2) { v.currentTime = Math.max(0, target); v.playbackRate = 1; }
    else if (!last.pa && Math.abs(drift) > 0.35) { v.playbackRate = drift > 0 ? 0.95 : 1.05; }
    else { v.playbackRate = 1; }
    const late = Math.abs(drift) < 1.2;
    state(last.pa ? "wait" : late ? "" : "wait", last.pa ? "host paused" : last.st ? "host is loading" : late ? "in step with " + (info ? info.host : "the host") : "catching up…");
  }, 500);
  v.addEventListener("timeupdate", () => {
    $("time").textContent = fmt(v.currentTime) + " / " + fmt(v.duration || (last && last.du) || 0);
    if (v.duration) $("prog").style.width = (v.currentTime / v.duration * 100) + "%";
  });

  $("mute").onclick = () => { v.muted = !v.muted; $("mute").textContent = v.muted ? "🔇" : "🔊"; };
  $("vol").oninput = (e) => { v.volume = +e.target.value; v.muted = false; $("mute").textContent = "🔊"; };
  $("fs").onclick = () => { const f = $("frame"); if (document.fullscreenElement) document.exitFullscreen(); else if (f.requestFullscreen) f.requestFullscreen(); else if (v.webkitEnterFullscreen) v.webkitEnterFullscreen(); };
  try { $("name").value = localStorage.getItem("couch-name") || ""; } catch {}
  $("name").addEventListener("keydown", (e) => { if (e.key === "Enter") $("go").click(); });
  $("go").onclick = () => {
    joined = true;
    try { localStorage.setItem("couch-name", $("name").value.trim()); } catch {}
    $("join").classList.add("hide");
    if (info) play(info.hls);
    v.play().catch(() => {});
    connect();
  };
  load();
})();
</script>
</body>
</html>`;
