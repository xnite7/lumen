#!/usr/bin/env python3
"""Revokes leftover development certificates that earlier CI builds made.

Each signed build runs on a fresh machine, so Xcode makes a new development
certificate every time and the account fills up. Their private keys are gone
with those machines. Only DEVELOPMENT certificates named "Created via API"
are touched; distribution certificates are never touched.
"""
import base64, json, os, sys, time, urllib.request
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.asymmetric.utils import decode_dss_signature

def b64(b): return base64.urlsafe_b64encode(b).rstrip(b"=")
key = serialization.load_pem_private_key(os.environ["P8"].encode(), None)
head = b64(json.dumps({"alg": "ES256", "kid": os.environ["KID"], "typ": "JWT"}).encode())
body = b64(json.dumps({"iss": os.environ["ISS"], "exp": int(time.time()) + 600, "aud": "appstoreconnect-v1"}).encode())
r, s = decode_dss_signature(key.sign(head + b"." + body, ec.ECDSA(hashes.SHA256())))
token = (head + b"." + body + b"." + b64(r.to_bytes(32, "big") + s.to_bytes(32, "big"))).decode()

def call(method, url):
    req = urllib.request.Request(url, method=method, headers={"Authorization": "Bearer " + token})
    with urllib.request.urlopen(req, timeout=30) as res:
        raw = res.read()
        return json.loads(raw) if raw else {}

url = "https://api.appstoreconnect.apple.com/v1/certificates?limit=200"
gone = kept = 0
while url:
    page = call("GET", url)
    for c in page.get("data", []):
        a = c.get("attributes", {})
        kind = a.get("certificateType", "")
        label = (a.get("name") or "") + " " + (a.get("displayName") or "")
        if kind in ("DEVELOPMENT", "IOS_DEVELOPMENT") and "Created via API" in label:
            try:
                call("DELETE", "https://api.appstoreconnect.apple.com/v1/certificates/" + c["id"])
                gone += 1
            except Exception as e:
                print("could not revoke one:", type(e).__name__)
        else:
            kept += 1
    url = page.get("links", {}).get("next")
print(f"revoked {gone} leftover CI development certificates, kept {kept} others")
