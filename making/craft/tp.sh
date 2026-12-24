# a pack to test with, from whatever's ready
cd /home/claude/cine3/craft && python3 finish.py > /dev/null && python3 - <<'P'
import json; J=json.load(open('parts/parts.json')); J.setdefault('plate',dict(at=[-3.0,-1.65,3.0,1.65])); json.dump(J,open('/tmp/pp.json','w'))
P
sed 's#parts/parts.json#/tmp/pp.json#' finish.py > finish_t.py && python3 finish_t.py out && rm finish_t.py && cd .. && python3 pack.py /home/claude/cine3/test.pack | tail -2 | head -1 | cut -c1-80
