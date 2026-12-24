cd /home/claude/cine3/craft
while pgrep -f "^python3 parts.py zip" >/dev/null; do sleep 2; done
python3 parts.py note paper > parts5.log 2>&1
python3 parts.py plate > parts4.log 2>&1
echo all > parts.done
