cd /home/claude/cine3/craft; for p in face top; do RES=.0115 python3 scene.py $p g_$p 1760 990 36 > out/$p.log 2>&1; done; echo done
