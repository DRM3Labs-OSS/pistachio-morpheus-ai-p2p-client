# Examples

Pistachio speaks the **OpenAI API**. If your code already talks to OpenAI, you
point it at Pistachio by changing **one line**: the base URL.

## Step 1: start the server

From the repo root (see the main [README](../README.md) to build it first):

```sh
pistachio serve
# now listening on http://localhost:19377
```

That's it. No API key, no signup. (You need a wallet with MOR + ETH on Base
configured first - see [docs/GETTING_STARTED.md](../docs/GETTING_STARTED.md).)

## Step 2: call it

Pick any model id from the catalog (`curl http://localhost:19377/inference/v1/models`).
The examples below use `llama-3.3-70b`.

### curl

```sh
curl http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.3-70b",
    "messages": [{ "role": "user", "content": "Say hi in five words." }]
  }'
```

### Python ([`chat.py`](./chat.py))

```sh
pip install openai
python chat.py
```

### TypeScript / Node ([`chat.ts`](./chat.ts))

```sh
npm install openai
node chat.ts
```

## Use it with Claude Code

Pistachio is also Anthropic-compatible, so you can run Claude Code against the
Morpheus network:

```sh
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
claude
```

## The one thing to remember

The base URL is `http://localhost:19377/inference`. Any OpenAI or Anthropic
client works by setting that and nothing else. The API key field is ignored in
local mode, so put any placeholder string there if your client requires one.
