#!/bin/sh
# ENV-008 regression test (Linux): the standalone app connects to nothing
# but its own server on 127.0.0.1 while a user opens documents, the source
# editor and the import page. Runs vdd-app under strace (all threads and
# child processes) and fails on any connect/sendto to another address.
# Needs strace, Node.js 22, a Chromium-based browser (BROWSER overrides) and
# the editor bundle (editors/web: npm run build).
#   tools/net-test/run.sh [path/to/vdd-app]
#
# dd:urn:uuid:e6d11bb6-43b5-4ac1-a1f7-91f322b77400?rel=verify
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
app=${1:-"$root/target/debug/vdd-app"}
if [ ! -x "$app" ]; then
  cargo build -q -p vdd-app
fi
media="$root/editors/vscode/media"
[ -f "$media/editor.js" ] || { echo "editor bundle missing: (cd editors/web && npm run build)"; exit 1; }
command -v strace >/dev/null || { echo "strace missing"; exit 1; }

dir=$(mktemp -d)
pid=
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  rm -r "$dir"
}
trap cleanup EXIT
port=$((47000 + $$ % 2000))
token=nettest$$
VDD_APP_CONFIG="$dir/config" strace -f -qq -e trace=connect,sendto,sendmsg -o "$dir/trace" \
  "$app" "$root/doc" --no-window --port "$port" --token "$token" --media "$media" --idle-exit 30 >"$dir/app.log" 2>&1 &
pid=$!
i=0
until curl -s -o /dev/null "http://127.0.0.1:$port/ping"; do
  i=$((i + 1))
  [ $i -lt 100 ] || { cat "$dir/app.log"; echo "FAIL: app did not start"; exit 1; }
  sleep 0.1
done

node "$root/tools/net-test/check.mjs" "http://127.0.0.1:$port/?token=$token" "$root/doc/VDDMan/05_Vrwrt/text.md"
# The app ends by itself once no page asks any more (--idle-exit). The
# idle time covers a slow first start of the browser (CI runners).
i=0
while kill -0 "$pid" 2>/dev/null; do
  i=$((i + 1))
  [ $i -lt 900 ] || { echo "FAIL: app did not exit"; exit 1; }
  sleep 0.1
done
pid=

# Every IPv4/IPv6 destination; only loopback is allowed.
grep -o 'sin6\?_addr=[^)]*)\|inet_pton(AF_INET6, "[^"]*"' "$dir/trace" | sort | uniq -c >"$dir/dest" || true
echo "== destinations of the app (count, address):"
cat "$dir/dest"
if grep -v 'inet_addr("127\.0\.0\.1")\|"::1"\|"::ffff:127\.0\.0\.1"' "$dir/dest" | grep -q .; then
  echo "FAIL: the app connected to another address (ENV-008)"
  grep -v 'AF_UNIX\|AF_NETLINK' "$dir/trace" | grep -v '127\.0\.0\.1\|"::1"' | head -n 20
  exit 1
fi
echo "== Netztest bestanden: nur 127.0.0.1"
