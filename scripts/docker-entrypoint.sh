#!/bin/sh

DATA_DIR="/root/.pistachio"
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
