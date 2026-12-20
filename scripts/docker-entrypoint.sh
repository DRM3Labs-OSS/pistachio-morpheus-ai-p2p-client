#!/bin/sh

# The serve process runs as the unprivileged `pistachio` user (uid 10001),
# never root. When started as root, this script only hands that user the data
# directory (a mounted volume is root-owned), then re-runs itself through setpriv.
RUN_UID=10001
RUN_GID=10001
export HOME="/home/pistachio"
DATA_DIR="$HOME/.pistachio"

if [ "$(id -u)" = "0" ]; then
  # Migration path: a deployment still mounting its volume at the old location
  # (/root/.pistachio) keeps its data. Point the new data dir at it and let the
  # unprivileged user traverse /root (0711: enter, never list).
  LEGACY_DIR="/root/.pistachio"
  if [ ! -e "$DATA_DIR" ] && [ -d "$LEGACY_DIR" ]; then
    echo "[entrypoint] legacy data dir $LEGACY_DIR found; linking $DATA_DIR to it (move the volume mount to $DATA_DIR)"
    chmod 0711 /root
    ln -s "$LEGACY_DIR" "$DATA_DIR"
  fi
  mkdir -p "$DATA_DIR"
  if ! chown -R "$RUN_UID:$RUN_GID" "$DATA_DIR"/; then
    echo "[entrypoint] cannot hand $DATA_DIR to uid $RUN_UID; refusing to run pistachio as root"
    exit 1
  fi
  # Drop root for good: everything below runs with no supplementary groups.
  exec setpriv --reuid="$RUN_UID" --regid="$RUN_GID" --clear-groups "$0" "$@"
fi

mkdir -p "$DATA_DIR"

# PISTACHIO_WIPE_DATA=true → clear all SQLite databases on boot.
# Set via your deployment environment as needed.
if [ "${PISTACHIO_WIPE_DATA}" = "true" ]; then
  echo "[entrypoint] PISTACHIO_WIPE_DATA=true — wiping $DATA_DIR/*.db"
  rm -f "$DATA_DIR"/*.db "$DATA_DIR"/*.db-journal "$DATA_DIR"/*.db-wal
fi

BACKOFF=1
MAX_BACKOFF=30

while true; do
  echo "[entrypoint] Starting pistachio serve"
  /app/pistachio serve
  EXIT_CODE=$?
  echo "[entrypoint] pistachio exited with code $EXIT_CODE — restarting in ${BACKOFF}s"
  sleep "$BACKOFF"
  BACKOFF=$((BACKOFF * 2))
  if [ "$BACKOFF" -gt "$MAX_BACKOFF" ]; then
    BACKOFF=$MAX_BACKOFF
  fi
done
# deployed 2026-06-01T14:31:46Z
