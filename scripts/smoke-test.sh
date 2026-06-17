#!/bin/bash
# smoke-test.sh — Cold test the inference gateway
#
# Queries available models, then sends a prompt to each one.
# Reports success/failure, latency, and token counts.
#
# Usage:
#   ./scripts/smoke-test.sh                          # defaults to localhost:3030
#   ./scripts/smoke-test.sh https://pistachio.inference.drm3.network
#   GATEWAY_API_KEY=drm3_sk_xxx ./scripts/smoke-test.sh

set -euo pipefail

# Default host — set to your machine's IP for network testing
HOST_MACHINE="${HOST_MACHINE:-localhost}"
PORT="${PORT:-3030}"
BASE_URL="${1:-http://$HOST_MACHINE:$PORT}"
API_KEY="${GATEWAY_API_KEY:-}"
PROMPTS=(
  "Say hello in one sentence."
  "What is 2+2? Answer in one word."
  "Write a haiku about AI."
)

# Auth header if key provided
AUTH_HEADER=""
if [ -n "$API_KEY" ]; then
  AUTH_HEADER="Authorization: Bearer $API_KEY"
fi

curl_cmd() {
  if [ -n "$AUTH_HEADER" ]; then
    curl -s -H "$AUTH_HEADER" "$@"
  else
    curl -s "$@"
  fi
}

echo "=========================================="
echo "  INFERENCE GATEWAY SMOKE TEST"
echo "  $BASE_URL"
echo "=========================================="
echo ""

# 1. Health check
echo "--- Health ---"
health=$(curl_cmd "$BASE_URL/inference/health")
status=$(echo "$health" | python3 -c "import sys,json; print(json.load(sys.stdin).get('status','?'))" 2>/dev/null || echo "FAIL")
lanes=$(echo "$health" | python3 -c "import sys,json; print(json.load(sys.stdin).get('totalLanes',0))" 2>/dev/null || echo "?")
echo "  Status: $status | Sessions: $lanes"
if [ "$status" != "ok" ]; then
  echo "  ABORT: Gateway not healthy"
  exit 1
fi
echo ""

# 2. Get models
echo "--- Models ---"
models_json=$(curl_cmd "$BASE_URL/inference/v1/models")
models=$(echo "$models_json" | python3 -c "
import sys, json
data = json.load(sys.stdin)
items = data.get('data', [])
for m in items:
    mid = m.get('id', '')
    # Only test models with active sessions
    lanes = m.get('lanes', 0)
    status = m.get('status', '')
    if lanes and lanes > 0 and status != 'provider_offline':
        print(mid)
" 2>/dev/null)

model_count=$(echo "$models" | grep -c . || echo 0)
echo "  Found $model_count models"
echo ""

if [ "$model_count" -eq 0 ]; then
  echo "  No models available. Stake MOR first."
  exit 1
fi

# 3. Test each model
echo "--- Inference Tests ---"
PASS=0
FAIL=0
TOTAL=0

while IFS= read -r model; do
  [ -z "$model" ] && continue

  # Pick a random prompt
  idx=$((RANDOM % ${#PROMPTS[@]}))
  prompt="${PROMPTS[$idx]}"

  TOTAL=$((TOTAL + 1))
  start_ms=$(python3 -c "import time; print(int(time.time()*1000))")

  response=$(curl_cmd -X POST \
    -H "Content-Type: application/json" \
    -d "{\"model\":\"$model\",\"messages\":[{\"role\":\"user\",\"content\":\"$prompt\"}],\"max_tokens\":50}" \
    --max-time 120 \
    "$BASE_URL/inference/v1/chat/completions" 2>&1)

  end_ms=$(python3 -c "import time; print(int(time.time()*1000))")
  latency=$((end_ms - start_ms))

  # Check if response has choices (success) or error
  has_error=$(echo "$response" | python3 -c "
import sys, json
try:
    d = json.load(sys.stdin)
    if 'error' in d:
        print(d['error'].get('message', d['error']) if isinstance(d['error'], dict) else d['error'])
    elif 'choices' in d and len(d['choices']) > 0:
        tokens = d.get('usage', {}).get('total_tokens', 0)
        content = d['choices'][0].get('message', {}).get('content', '')[:60]
        print(f'OK|{tokens}|{content}')
    else:
        print('UNKNOWN')
except:
    print('PARSE_ERROR')
" 2>/dev/null)

  if echo "$has_error" | grep -q "^OK|"; then
    tokens=$(echo "$has_error" | cut -d'|' -f2)
    preview=$(echo "$has_error" | cut -d'|' -f3-)
    echo "  PASS  $model  ${latency}ms  ${tokens}tok  \"$preview...\""
    PASS=$((PASS + 1))
  else
    echo "  FAIL  $model  ${latency}ms  $has_error"
    FAIL=$((FAIL + 1))
  fi

done <<< "$models"

echo ""
echo "=========================================="
echo "  RESULTS: $PASS/$TOTAL passed, $FAIL failed"
echo "=========================================="
exit $FAIL
