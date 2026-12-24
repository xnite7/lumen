# The crash reports testers shared, from App Store Connect, into one file. Prints counts only.
import json, os, sys, time
import jwt, requests

API = "https://api.appstoreconnect.apple.com"


def get(path, **q):
    t = int(time.time())
    tok = jwt.encode({"iss": os.environ["ISS"], "iat": t, "exp": t + 600, "aud": "appstoreconnect-v1"}, os.environ["P8"], algorithm="ES256", headers={"kid": os.environ["KID"]})
    r = requests.get(path if path.startswith("http") else API + path, params=q, headers={"Authorization": "Bearer " + tok}, timeout=60)
    return r.status_code, (r.json() if r.content else {})


out = {}
code, apps = get("/v1/apps", **{"filter[bundleId]": "com.midnite.couch"})
app = apps["data"][0]["id"]
code, subs = get(f"/v1/apps/{app}/betaFeedbackCrashSubmissions", **{"limit": 30, "sort": "-createdDate", "include": "build"})
print("shared crashes: HTTP", code, "count", len(subs.get("data", [])))
builds = {b["id"]: b["attributes"].get("version") for b in subs.get("included", []) if b["type"] == "builds"}
out["errors"] = subs.get("errors")
out["crashes"] = []
for s in subs.get("data", []):
    a = s["attributes"]
    keep = {k: a.get(k) for k in ("createdDate", "deviceModel", "osVersion", "deviceFamily", "appUptimeInMilliseconds", "diskBytesAvailable", "batteryPercentage", "connectionType", "comment")}
    keep["build"] = builds.get((s.get("relationships", {}).get("build", {}).get("data") or {}).get("id"))
    c, log = get(f"/v1/betaFeedbackCrashSubmissions/{s['id']}/crashLog")
    keep["log"] = (log.get("data") or {}).get("attributes", {}).get("logText")
    out["crashes"].append(keep)
# what Apple's own diagnostics have (hangs, launches, disk writes) for the newest builds
code, b = get("/v1/builds", **{"filter[app]": app, "limit": 6, "sort": "-uploadedDate"})
out["builds"] = []
for x in b.get("data", []):
    c, d = get(f"/v1/builds/{x['id']}/diagnosticSignatures", limit=20)
    out["builds"].append({"version": x["attributes"].get("version"), "status": c, "signatures": [i["attributes"] for i in d.get("data", [])]})
print("builds looked at:", len(out["builds"]))
json.dump(out, open(sys.argv[1], "w"))
