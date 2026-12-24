while pgrep -f "m1.py you" >/dev/null; do sleep 3; done
RES=.0115 SPP=34 python3 m1.py you > out/m2.log 2>&1; echo done >> out/m2.log
