/**
 * Minimal Pistachio example using the OpenAI TypeScript/Node SDK.
 *
 * Usage:
 *   npm install openai
 *   pistachio serve          # start gateway in another terminal
 *   node chat.ts             # Node >= 22.6 runs TypeScript directly
 */

import OpenAI from "openai";

const client = new OpenAI({
  baseURL: process.env.PISTACHIO_BASE_URL ?? "http://localhost:19377/inference/v1",
  apiKey: process.env.GATEWAY_API_KEY ?? "not-needed-locally",
});

const response = await client.chat.completions.create({
  model: process.env.PISTACHIO_MODEL ?? "deepseek-v4-flash",
  messages: [{ role: "user", content: "Say hi in five words." }],
});

console.log(response.choices[0]?.message?.content ?? "");
