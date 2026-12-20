#!/usr/bin/env bash
set -euo pipefail

image=${1:-pistachio:local-qa}
container=$(docker run --detach --rm --network none "$image")
trap 'docker stop --time 2 "$container" >/dev/null 2>&1 || true' EXIT

get() {
    docker exec "$container" bash -ec '
        exec 3<>/dev/tcp/127.0.0.1/19377
        printf "GET %s HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n" "$1" >&3
        timeout 5 cat <&3
    ' _ "$1"
}

health=
for attempt in {1..15}; do
    if health=$(get /inference/health 2>/dev/null); then
        break
    fi
    sleep 1
done
if ! grep -q '^HTTP/1.1 200 ' <<< "$health" || ! grep -q '"mode":"setup"' <<< "$health"; then
    docker logs "$container" >&2
    exit 1
fi

dashboard=$(get /)
grep -q '^HTTP/1.1 200 ' <<< "$dashboard"
asset=$(sed -nE 's/.*src="(\/assets\/[^\"]+\.js)".*/\1/p' <<< "$dashboard" | head -n 1)
test -n "$asset"
javascript=$(get "$asset")
grep -q '^HTTP/1.1 200 ' <<< "$javascript"

docker exec "$container" bash -ec '
    for task in /proc/[0-9]*/comm; do
        if read -r process < "$task" && [ "$process" = pistachio ]; then
            awk '\''$1 == "Uid:" && $2 == 10001 && $3 == 10001 { ok = 1 } END { exit !ok }'\'' "${task%/comm}/status"
            exit $?
        fi
    done
    exit 1
'
printf 'Pistachio setup, dashboard, JavaScript and runtime UID verified in %s\n' "$image"
