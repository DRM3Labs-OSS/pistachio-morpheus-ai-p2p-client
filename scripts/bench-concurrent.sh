#!/usr/bin/env bash
set -euo pipefail

DURATION_SECS="${1:-180}"
CONCURRENCY="${2:-14}"
HOST="${3:-https://prod.pistachio.inference.drm3.network/inference/v1/chat/completions}"
KEY="${4:-${PISTACHIO_GATEWAY_KEY:?Set PISTACHIO_GATEWAY_KEY, or pass the gateway key as arg 4. Never hardcode a real key here.}}"

MODELS=("kimi-k2.6" "glm-5.1-non-thinking")
PROMPT="Write a detailed paragraph about the history of computing, covering at least 5 major milestones. Be thorough and specific with dates and names."

TIMESTAMP=$(date +%Y%m%d-%H%M%S)
TSV_FILE="bench-results-${TIMESTAMP}.tsv"
TMP_DIR=$(mktemp -d)

trap 'rm -rf "$TMP_DIR"' EXIT

printf "request_num\tmodel\tlatency_s\tstatus\ttimestamp\n" > "$TSV_FILE"

REQUEST_NUM=0
ACTIVE=0
END_TIME=$(($(date +%s) + DURATION_SECS))

printf "Benchmark: %d seconds, %d concurrent, %s\n" "$DURATION_SECS" "$CONCURRENCY" "$HOST"
printf "Models: %s\n" "${MODELS[*]}"
printf "Results: %s\n\n" "$TSV_FILE"

fire_request() {
    local num=$1
    local model=${MODELS[$((num % ${#MODELS[@]}))]}
    local out_file="${TMP_DIR}/req-${num}"
    local ts
    ts=$(date +%s)

    local body
    body=$(printf '{"model":"%s","messages":[{"role":"user","content":"%s"}],"max_tokens":600}' "$model" "$PROMPT")

    local http_code latency
    http_code=$(curl -s -o "${out_file}.body" -w '%{http_code}\n%{time_total}' \
        -X POST "$HOST" \
        -H "Content-Type: application/json" \
        -H "Authorization: Bearer ${KEY}" \
        -d "$body" \
        --connect-timeout 10 \
        --max-time 120 2>"${out_file}.err" || echo "000")

    latency=$(echo "$http_code" | tail -1)
    http_code=$(echo "$http_code" | head -1)

    if [ -z "$latency" ] || [ "$latency" = "000" ]; then
        latency="0.000"
    fi

    printf "%d\t%s\t%s\t%s\t%d\n" "$num" "$model" "$latency" "$http_code" "$ts" >> "$TSV_FILE"
    rm -f "${out_file}.body" "${out_file}.err"
}

while [ "$(date +%s)" -lt "$END_TIME" ]; do
    while [ "$ACTIVE" -ge "$CONCURRENCY" ]; do
        wait -n 2>/dev/null || true
        ACTIVE=$((ACTIVE - 1))
    done

    REQUEST_NUM=$((REQUEST_NUM + 1))
    fire_request "$REQUEST_NUM" &
    ACTIVE=$((ACTIVE + 1))

    ELAPSED=$(( $(date +%s) - (END_TIME - DURATION_SECS) ))
    if [ $((REQUEST_NUM % 10)) -eq 0 ]; then
        printf "\r  [%ds/%ds] %d requests fired, %d active   " "$ELAPSED" "$DURATION_SECS" "$REQUEST_NUM" "$ACTIVE"
    fi
done

wait
printf "\r  Done. Waiting for stragglers...                    \n"

TOTAL=$(tail -n +2 "$TSV_FILE" | wc -l | tr -d ' ')
SUCCESSES=$(tail -n +2 "$TSV_FILE" | awk -F'\t' '$4 == "200" { n++ } END { print n+0 }')
FAILURES=$((TOTAL - SUCCESSES))

if [ "$TOTAL" -gt 0 ]; then
    SUCCESS_RATE=$(awk "BEGIN { printf \"%.1f\", ($SUCCESSES / $TOTAL) * 100 }")
else
    SUCCESS_RATE="0.0"
fi

LATENCIES=$(tail -n +2 "$TSV_FILE" | awk -F'\t' '{ print $3 }' | sort -n)

percentile() {
    local pct=$1
    local count
    count=$(echo "$LATENCIES" | wc -l | tr -d ' ')
    if [ "$count" -eq 0 ]; then
        echo "0.000"
        return
    fi
    local idx
    idx=$(awk "BEGIN { printf \"%d\", ($pct / 100) * $count + 0.5 }")
    if [ "$idx" -lt 1 ]; then idx=1; fi
    if [ "$idx" -gt "$count" ]; then idx=$count; fi
    echo "$LATENCIES" | sed -n "${idx}p"
}

P50=$(percentile 50)
P95=$(percentile 95)
P99=$(percentile 99)

FIRST_TS=$(tail -n +2 "$TSV_FILE" | head -1 | awk -F'\t' '{ print $5 }')
LAST_TS=$(tail -n +2 "$TSV_FILE" | tail -1 | awk -F'\t' '{ print $5 }')
if [ -n "$FIRST_TS" ] && [ -n "$LAST_TS" ] && [ "$LAST_TS" -gt "$FIRST_TS" ]; then
    WALL_SECS=$((LAST_TS - FIRST_TS))
    if [ "$WALL_SECS" -gt 0 ]; then
        RPS=$(awk "BEGIN { printf \"%.2f\", $TOTAL / $WALL_SECS }")
    else
        RPS="$TOTAL"
    fi
else
    RPS="N/A"
fi

printf "\n"
printf "========================================\n"
printf "  Benchmark Summary\n"
printf "========================================\n"
printf "  Duration:        %s seconds\n" "$DURATION_SECS"
printf "  Concurrency:     %s\n" "$CONCURRENCY"
printf "  Total requests:  %s\n" "$TOTAL"
printf "  Successes:       %s\n" "$SUCCESSES"
printf "  Failures:        %s\n" "$FAILURES"
printf "  Success rate:    %s%%\n" "$SUCCESS_RATE"
printf "  Requests/sec:    %s\n" "$RPS"
printf "  P50 latency:     %ss\n" "$P50"
printf "  P95 latency:     %ss\n" "$P95"
printf "  P99 latency:     %ss\n" "$P99"
printf "========================================\n"

if [ "$FAILURES" -gt 0 ]; then
    printf "\n  Failures by HTTP status:\n"
    tail -n +2 "$TSV_FILE" | awk -F'\t' '$4 != "200" { counts[$4]++ } END { for (s in counts) printf "    %s: %d\n", s, counts[s] }' | sort
fi

printf "\n  Raw results: %s\n" "$TSV_FILE"
