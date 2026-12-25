// couch on TestFlight: the newest TestFlight build's version, where its GitHub Action is (queued, building, uploading, sent, failed),
// and what changed since the last good build (commit titles). Public GitHub API, no key.
const REPO = "xnite7/lumen", API = "https://api.github.com/repos/" + REPO;
const FULL = { maxWidth: "infinity", maxHeight: "infinity" };
const system = ({ ground = { light: "#FFFFFF", dark: "#1F1F1F" }, well = { light: "#F4F4F4", dark: "#2C2C2C" }, ink = { light: "#1A1A1A", dark: "#EFEFEF" }, gray = { light: "#1A1A1AB3", dark: "#EFEFEFB3" }, accent = ink, muted = { light: "#1A1A1A9E", dark: "#EFEFEF8C" } } = {}) => {
  const t = (s, font, weight, o = {}) => Text(String(s), { font, weight, color: ink, lineLimit: 1, ...o }), pill = (label, color, { icon, font = 15, ...o }) => HStack({ spacing: 6, clip: "capsule", ...o }, icon ? Icon(icon, { font: 17, weight: "semibold", color }) : null, t(label, font, "semibold", { color, padding: { trailing: icon ? 4 : 0 } }));
  return { ground, well, ink, gray, accent, muted, t, second: (s, font = 15, o = {}) => t(s, font, "regular", { color: gray, ...o }),
    round: (icon, label, action, args, o = {}) => Button({ action, args }, Icon(icon, { label, font: 17, color: gray, width: 32, height: 32, ...o })),
    hero: (label, value, font = 34, o = {}) => VStack({ align: "leading", spacing: 2 }, t(label, 15, "regular", { color: gray }), t(value, font, "bold", { contentTransition: "numericText", accentable: true, ...o })),
    root: { containerBackground: { linear: [ground, ground] }, tint: accent, color: ink, design: "rounded", lineGap: 3, padding: 4, ...FULL } }; };
const S = system({ ground: { light: "#930660", dark: "#61073F" }, well: { light: "#79014E", dark: "#49022E" }, ink: { light: "#FFFFFF", dark: "#FFFFFF" }, gray: { light: "#FFFFFFC7", dark: "#FFFFFFB8" }, accent: { light: "#FED2A0", dark: "#FED2A0" }, muted: { light: "#FFFFFFBF", dark: "#FFFFFF9E" } });
const { t, second, hero, round, gray, muted, accent, ink } = S;
const STOPS = ["Queued", "Build", "Upload", "TestFlight"];
const LEFT = { maxWidth: "infinity", frameAlign: "leading" };

async function getJSON(url, name) {
  const r = await fetch(url, { headers: { Accept: "application/vnd.github+json" } });
  if (!r.ok) throw new Error("HTTP " + r.status + " for " + name + ": " + (await r.text()).slice(0, 200));
  return r.json();
}

// what a step is doing, in a word or two
const stepWord = name => {
  const n = (name || "").toLowerCase();
  if (n.includes("signed build") || n.includes("app store")) return "Uploading";
  if (n.includes("build")) return "Compiling";
  if (n.includes("screenshot")) return "Screenshots";
  if (n.includes("publish") || n.includes("upload-artifact")) return "Saving the .ipa";
  if (n.includes("xcode") || n.includes("generate") || n.includes("checkout") || n.includes("set up")) return "Setting up";
  return "Working";
};

// the run's place on the line: 0 queued, 1 build, 2 upload, 3 on TestFlight; and how it ended
function readRun(run, jobs) {
  const steps = jobs?.jobs?.[0]?.steps || [];
  const upAt = steps.findIndex(s => /signed build|app store/i.test(s.name || ""));
  const now = steps.find(s => s.status === "in_progress"), bad = steps.find(s => s.conclusion === "failure");
  const at = s => (upAt >= 0 && steps.indexOf(s) >= upAt ? 2 : 1);
  let stop = 0, kind = "queued", word = "Queued";
  if (run.status === "in_progress") { stop = now ? at(now) : 1; kind = "running"; word = now ? stepWord(now.name) : "Building"; }
  else if (run.status === "completed") {
    if (run.conclusion === "success") { stop = 3; kind = "done"; word = "Sent to TestFlight"; }
    else if (run.conclusion === "cancelled" || !bad) { stop = steps.some(s => s.conclusion === "success" && /build/i.test(s.name)) ? 1 : 0; kind = "failed"; word = run.conclusion === "cancelled" ? "Cancelled" : "Didn't start"; }
    else { stop = at(bad); kind = "failed"; word = stop === 2 ? "Upload failed" : "Build failed"; }
  }
  return { n: run.run_number, kind, word, short: kind === "done" ? "On TestFlight" : word, stop, url: run.html_url, started: Date.parse(run.run_started_at || run.created_at), updated: Date.parse(run.updated_at) };
}

widget = {
  layout: 2,
  leftOut: { small: ["refresh"], medium: ["refresh"] },
  initialState: { run: null, changes: [], history: [] },
  refreshMinutes: 15,
  async load(ctx) {
    const list = (await getJSON(API + "/actions/workflows/ios-native.yml/runs?branch=testflight&per_page=6", "runs")).workflow_runs || [];
    if (!list.length) throw new Error("no TestFlight runs");
    const top = list[0];
    const jobs = top.status === "completed" && top.conclusion === "success" ? null : await getJSON(API + "/actions/runs/" + top.id + "/jobs", "jobs");
    const prev = list.slice(1).find(r => r.conclusion === "success");
    const commits = await getJSON(API + "/commits?sha=" + top.head_sha + "&per_page=12", "commits");
    const changes = [];
    for (const c of commits) {
      if (prev && c.sha === prev.head_sha) break;
      const title = (c.commit?.message || "").split("\n")[0].replace(/^iOS( player)?:\s*/i, "").trim();
      if (!title || /^CI:/i.test(title)) continue;
      // (1 commit often says 2 or 3 things, "a, b + c": each is a change of its own)
      for (const part of title.split(/,\s+|\s+\+\s+|;\s+/)) {
        const p = part.replace(/\s*\([^)]*\)\s*$/, "").trim();
        if (p.length > 2) changes.push({ t: p.charAt(0).toUpperCase() + p.slice(1), url: c.html_url });
      }
    }
    if (!changes.length) changes.push({ t: (top.head_commit?.message || "").split("\n")[0], url: top.html_url });
    ctx.state.run = readRun(top, jobs);
    ctx.state.changes = changes.slice(0, 12);
    ctx.state.history = list.map(r => ({ n: r.run_number, ok: r.conclusion === "success", live: r.status !== "completed", url: r.html_url,
      min: Math.max(0, Math.round((Date.parse(r.updated_at) - Date.parse(r.run_started_at || r.created_at)) / 60000)) })).reverse();
    ctx.state.at = ctx.now;
  },
  actions: { async refresh(ctx) { await widget.load(ctx); } },
  relevantNow(ctx) { return ctx.state.run?.kind === "running" || ctx.state.run?.kind === "queued"; },

  render(ctx) {
    const f = ctx.family, run = ctx.state.run, changes = ctx.state.changes || [];
    // when it finished: the time today, else the day too
    const when = ms => { const fmt = o => new Intl.DateTimeFormat(ctx.locale, { timeZone: ctx.timeZone, ...o }).format(ms);
      const ymd = x => new Intl.DateTimeFormat("en-US", { timeZone: ctx.timeZone, year: "numeric", month: "numeric", day: "numeric" }).format(x), same = ymd(ms) === ymd(ctx.now);
      return same ? fmt({ hour: "numeric", minute: "2-digit", hour12: ctx.units.hours === 12 }) : fmt({ weekday: "short", hour: "numeric", minute: "2-digit", hour12: ctx.units.hours === 12 }); };
    const version = run ? "1.1." + run.n : "1.1.—";
    const icon = !run ? "hourglass" : run.kind === "done" ? "check-circle" : run.kind === "failed" ? "x-circle" : run.kind === "running" ? "gear-six" : "hourglass";
    const status = (font = 15) => HStack({ spacing: 6, ...LEFT },
      Icon(icon, { font: 17, style: "fill", color: accent, label: run ? run.word : "Waiting" }),
      t(run ? run.word : "Waiting for GitHub", font, "semibold", { color: accent, fixedSize: true }),
      run && (run.kind === "running" || run.kind === "queued") ? Text({ date: run.started, style: "timer" }, { font, color: gray, monospacedDigit: true, lineLimit: 1 })
        : run ? Text("at " + when(run.updated), { font, color: gray, lineLimit: 1, fixedSize: true }) : null);
    // the tracking line: 4 stops, the reached ones filled, a cross where it stopped
    const track = (labels, w) => {
      const reached = run ? run.stop : -1, failed = run?.kind === "failed";
      const dot = i => {
        const on = i <= reached, x = failed && i === reached;
        // reached: filled; where it stopped: a ring; still to come: faint
        return x ? Circle({ stroke: accent, lineWidth: 4, width: 16, height: 16, label: "Stopped at " + STOPS[i] })
          : Circle({ fill: on ? accent : { color: ink, opacity: 0.2 }, width: 16, height: 16, label: STOPS[i] + (on ? " done" : " to come") });
      };
      const seg = i => Capsule({ fill: i < reached || (i === reached && !failed && reached === 3) ? accent : { color: ink, opacity: 0.2 }, height: 4, maxWidth: "infinity" });
      const line = HStack({ spacing: 4, maxWidth: "infinity" }, dot(0), seg(0), dot(1), seg(1), dot(2), seg(2), dot(3));
      if (!labels) return line;
      return VStack({ spacing: 6, maxWidth: "infinity" }, line,
        HStack({ spacing: 0, maxWidth: "infinity" }, STOPS.map((s, i) => Text(s, { font: 13, color: i <= (run ? run.stop : -1) ? ink : muted, weight: i === (run ? run.stop : -1) ? "semibold" : "regular", lineLimit: 1, maxWidth: "infinity", frameAlign: i === 0 ? "leading" : i === 3 ? "trailing" : "center" }))));
    };
    const refresh = round("arrow-clockwise", "Refresh", "refresh", {}, { frameAlign: "trailing" });
    const rowBody = (c, h, font, lines) => HStack({ height: h, maxWidth: "infinity" },
      Text(c.t, { font, weight: "semibold", color: ink, lineLimit: lines, maxWidth: "infinity", frameAlign: "leading" }));
    // (each change opens its commit; in small the rows are words only)
    const row = (c, h, font = 15, lines = 2) => f === "small" ? rowBody(c, h, font, lines) : Link(c.url, rowBody(c, h, font, lines));
    const list = (h, font = 15, head = 17) => List({ id: "changes", spacing: 0 },
      Header({ height: 32, spacing: 8 }, Text(changes.length === 1 ? "1 change" : changes.length + " changes", { font: head, weight: "semibold", color: ink, lineLimit: 1, minScale: 0.8, maxWidth: "infinity", frameAlign: "leading" }), f === "small" ? null : refresh),
      changes.map(c => row(c, h, font)));
    const top = (font) => Link(run ? run.url : "https://github.com/" + REPO + "/actions", VStack({ align: "leading", spacing: 6, ...LEFT }, hero("couch on TestFlight", version, font), status()));

    if (f === "small") return VStack({ ...S.root, align: "leading", spacing: 0 },
      HStack({ spacing: 6, height: 24, ...LEFT },
        t(version, 20, "bold", { accentable: true, fixedSize: true }), Icon(icon, { font: 17, style: "fill", color: accent, label: run ? run.word : "Waiting" }), Spacer({ minLength: 0 })),
      List({ id: "changes", spacing: 0 },
        Header({ height: 28 }, Text(changes.length === 1 ? "1 change" : changes.length + " changes", { font: 13, weight: "semibold", color: gray, lineLimit: 1, minScale: 0.8, maxWidth: "infinity", frameAlign: "leading" })),
        // (each page: 1 change, and under it where the build is on its way to TestFlight)
        changes.map(c => VStack({ height: 70, spacing: 6, maxWidth: "infinity" },
          Text(c.t, { font: 13, weight: "semibold", color: ink, lineLimit: 3, maxWidth: "infinity", frameAlign: "leading" }), Spacer({ minLength: 0 }), track(false)))));
    if (f === "medium") return HStack({ ...S.root, align: "top", spacing: 16 },
      VStack({ align: "leading", spacing: 0, width: 140, maxHeight: "infinity" },
        t("TestFlight", 15, "regular", { color: gray }), t(version, 28, "bold", { accentable: true, contentTransition: "numericText" }),
        Spacer({ minLength: 4 }), HStack({ spacing: 4, ...LEFT }, Icon(icon, { font: 17, style: "fill", color: accent, label: run ? run.word : "Waiting" }), t(run ? run.short : "Waiting", 13, "semibold", { color: accent })),
        Spacer({ minLength: 6 }), track(false)),
      List({ id: "changes", spacing: 0 }, changes.map(c => row(c, Math.floor((ctx.height - 64) / 2), 13))));
    // the last builds: how long each took (a bar), sent or not (filled or faint, with a word under it)
    const hist = (barH) => {
      const h = ctx.state.history || [], most = Math.max(1, ...h.map(b => b.min || 0));
      return VStack({ align: "leading", spacing: 8, ...LEFT }, t("Last builds, in minutes", 15, "semibold"),
        HStack({ align: "bottom", spacing: 8, maxWidth: "infinity" }, h.map(b => Link(b.url, VStack({ spacing: 4, maxWidth: "infinity" },
          t(b.live ? "now" : String(b.min), 13, "semibold", { color: ink, monospacedDigit: true }),
          ZStack({ align: "bottom", height: barH, maxWidth: "infinity", frameAlign: "bottom" },
            Capsule({ fill: b.ok ? accent : { color: ink, opacity: 0.25 }, width: 16, height: Math.max(16, (b.min || 0) / most * barH), frameAlign: "bottom", label: "1.1." + b.n + (b.live ? " building" : b.ok ? " sent" : " failed") + ", " + b.min + " minutes" })),
          t(b.live ? "…" + b.n : b.ok ? String(b.n) : "✕ " + b.n, 13, "regular", { color: b.ok ? gray : muted, monospacedDigit: true }))))));
    };
    const tall = f === "extraLarge", wide = f === "extraWide";
    const left = VStack({ align: "leading", spacing: 16, ...LEFT }, top(34), track(true), tall ? hist(120) : wide ? hist(78) : null);
    if (wide) return HStack({ ...S.root, align: "top", spacing: 32 }, VStack({ align: "leading", spacing: 0, ...FULL }, left), VStack({ ...FULL }, list((ctx.height - 68) / 5)));
    // rows that fill the room left under the top: 3 in large, 4 in extra large
    return VStack({ ...S.root, align: "leading", spacing: 16 }, left, list(Math.max(40, Math.floor((ctx.height - (tall ? 429 : 227)) / (tall ? 4 : 3)))));
  },
  extraWide: ctx => widget.render(ctx),

  lockScreen: {
    circular: ctx => { const r = ctx.state.run; return Gauge({ value: r ? r.stop + (r.kind === "done" ? 1 : 0) : 0, min: 0, max: 4, label: "TF", valueLabel: r ? String(r.n) : "—", style: "circularCapacity" }); },
    rectangular: ctx => { const r = ctx.state.run; return VStack({ align: "leading", spacing: 0, maxWidth: "infinity", frameAlign: "leading" },
      Text("couch " + (r ? "1.1." + r.n : ""), { font: 15, weight: "semibold", lineLimit: 1 }),
      Text(r ? r.word : "Waiting for GitHub", { font: 15, lineLimit: 1, minScale: 0.6 }),
      Progress({ value: r ? r.stop + (r.kind === "done" ? 1 : 0) : 0, total: 4 })); },
    inline: ctx => { const r = ctx.state.run; return Text(r ? "couch 1.1." + r.n + " · " + (r.kind === "done" ? "Sent" : r.word) : "couch TestFlight"); },
  },
};
