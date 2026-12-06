#!/usr/bin/env bash
# Local Brill: Thorvald Aagaard's private Brill image, for our own testing
# only (never redistribute, push or publish it; docs/TOOLS.md §1).
#
#   scripts/brill-local.sh start    # Colima up, run the container, wait until GET / answers
#   scripts/brill-local.sh stop     # stop and remove the container; Colima too if nothing else runs
#   scripts/brill-local.sh status   # running?, image digest, /version
#   scripts/brill-local.sh pull     # pull :latest again (a new digest gets a new cache)
#
# Started on demand, no restart policy. BRILL_IMAGE (default
# ghcr.io/thorvaldaagaard/brill:latest; an @sha256: reference pins a
# version), BRILL_PORT (5200), BRILL_CONTAINER (brill).
# The container's CPU counts against cpu-gate: run the work that drives it
# through ./cpu-gate.sh with the grant its requests use.
set -euo pipefail

IMAGE="${BRILL_IMAGE:-ghcr.io/thorvaldaagaard/brill:latest}"
PORT="${BRILL_PORT:-5200}"
NAME="${BRILL_CONTAINER:-brill}"
URL="http://localhost:${PORT}"

colima_up() {
    colima status >/dev/null 2>&1 || { echo "starting colima..." >&2; colima start >&2; }
}

running() {
    [ "$(docker inspect -f '{{.State.Running}}' "$NAME" 2>/dev/null)" = "true" ]
}

digest() {
    local img
    img=$(docker inspect -f '{{.Image}}' "$NAME")
    docker image inspect -f '{{range .RepoDigests}}{{println .}}{{end}}' "$img" | head -1 | sed 's/.*@//'
}

wait_healthy() {
    local i
    for i in $(seq 1 120); do
        if curl -fsS -m 2 "$URL/" >/dev/null 2>&1; then
            echo "up after ${i}s: $URL" >&2
            return 0
        fi
        sleep 1
    done
    echo "no answer on / after 120 s; docker logs $NAME:" >&2
    docker logs --tail 30 "$NAME" >&2 || true
    return 1
}

case "${1:-status}" in
start)
    colima_up
    if running; then
        echo "already running" >&2
    else
        docker rm -f "$NAME" >/dev/null 2>&1 || true
        docker image inspect "$IMAGE" >/dev/null 2>&1 || docker pull "$IMAGE" >&2
        docker run -d --name "$NAME" --platform linux/amd64 --restart no -p "127.0.0.1:${PORT}:5200" "$IMAGE" >/dev/null
    fi
    wait_healthy
    echo "image digest: $(digest)" >&2
    ;;
stop)
    docker rm -f "$NAME" >/dev/null 2>&1 && echo "stopped $NAME" >&2 || echo "not running" >&2
    # Colima too, unless another container still runs in it.
    if command -v colima >/dev/null 2>&1 && colima status >/dev/null 2>&1; then
        # The idle buildx builder (buildx_buildkit_*) starts with Colima; it
        # doesn't count.
        if [ -z "$(docker ps --format '{{.Names}}' 2>/dev/null | grep -v '^buildx_buildkit_')" ]; then
            colima stop >/dev/null 2>&1 && echo "stopped Colima" >&2
        else
            echo "Colima left running: other containers are up" >&2
        fi
    fi
    ;;
status)
    if colima status >/dev/null 2>&1 && running; then
        echo "running: $URL, image digest $(digest)"
        curl -fsS -m 5 "$URL/version" 2>/dev/null && echo || echo "(no /version answer)"
    else
        echo "not running"
        exit 1
    fi
    ;;
pull)
    colima_up
    docker pull "$IMAGE" >&2
    ;;
*)
    echo "usage: $0 start|stop|status|pull" >&2
    exit 2
    ;;
esac
