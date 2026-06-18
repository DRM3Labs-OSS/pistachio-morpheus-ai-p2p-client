"""
Minimal Pistachio example: the OpenAI Python SDK, pointed at your local Pistachio.

  pip install openai
  pistachio serve      # in another terminal
  python chat.py

The only Pistachio-specific line is base_url. The api_key is ignored in local
mode, so any placeholder works.
"""

from openai import OpenAI

client = OpenAI(
    base_url="http://localhost:19377/inference/v1",
    api_key="not-needed-locally",
)

resp = client.chat.completions.create(
    model="llama-3.3-70b",  # any id from /inference/v1/models
    messages=[{"role": "user", "content": "Say hi in five words."}],
)

print(resp.choices[0].message.content)
