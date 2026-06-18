// Minimal Pistachio example: the OpenAI Node SDK, pointed at your local Pistachio.
//
//   npm install openai
//   pistachio serve      // in another terminal
//   node chat.mjs
//
// The only Pistachio-specific line is baseURL. The apiKey is ignored in local
// mode, so any placeholder works.

import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "http://localhost:19377/inference/v1",
  apiKey: "not-needed-locally",
});

const resp = await client.chat.completions.create({
  model: "llama-3.3-70b", // any id from /inference/v1/models
  messages: [{ role: "user", content: "Say hi in five words." }],
});

console.log(resp.choices[0].message.content);
