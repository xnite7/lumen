set -e
cd /home/claude/cine4; L=${1:-lf5}; R=${2:-rf5}
for f in stills.json film.mp4 ads.mp4 ads2.mp4 index.html; do [ -e pub/$f ] || ln -s /home/claude/cine2/pub/$f pub/$f; done
[ "$3" = room ] || { python3 export4.py $L/ 2>&1 | grep -E "^(light|oidn|bin|no )|Error|assert" ; python3 split.py; }
python3 export4r.py $R/ 2>&1 | grep -E "^(bin)|Error|lost"
node export4.cjs 2>&1 | tail -12
python3 pack4.py /home/claude/th/new.pack
