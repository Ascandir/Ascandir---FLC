trap "pkill -9 -u builder ascandir-flc; pkill -9 openbox; pkill -f dnd-server; pkill -9 python3" EXIT
cd tests/browser
openbox & node dnd-server.mjs &
sleep 1
/usr/bin/ascandir-flc --join http://127.0.0.1:30123/join 2>/dev/null &
sleep 12
TOP=$(xdotool search --name '^Foundry VTT' | tail -1)
echo "TOP $TOP"; xwininfo -id $TOP -tree
for w in $TOP $(xwininfo -id $TOP -tree | grep -oE '^ +0x[0-9a-f]+'); do echo "== $w"; xprop -id $w | grep -E 'Xdnd|WM_CLASS|WM_STATE\(|_NET_WM_PID'; done
CHILD=$(xwininfo -id $TOP -children | grep -oE '^ +0x[0-9a-f]+' | head -1 | tr -d ' ')
try() {
  echo "### $1"; python3 $2 covers/wald.webp & P=$!; sleep 3
  xdotool mousemove 60 30 mousedown 1
  for i in $(seq 1 20); do sleep .06; xdotool mousemove $((60+i*37)) $((30+i*25)); done
  sleep 1; xdotool mouseup 1; sleep 3; kill $P; sleep 1
}
python3 drop-control.py & C=$!; sleep 2
try "Kontrolle gtk" drag-source.py | sort | uniq -c
try "Kontrolle qt" drag-qt.py | sort | uniq -c
kill $C; sleep 1
try "gtk, unveraendert" drag-source.py
try "qt, unveraendert" drag-qt.py
xprop -id $TOP -remove XdndAware
try "gtk, ohne aeussere Annahme" drag-source.py
try "qt, ohne aeussere Annahme" drag-qt.py
python3 proxy.py $TOP 0x$(xwininfo -id $TOP -tree | grep -oE '0x80[0-9a-f]+' | head -1 | cut -c3-)
try "gtk, proxy" drag-source.py
try "qt, proxy" drag-qt.py
