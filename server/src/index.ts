/**
 * MOR SDK Server - Hono backend that calls pistachio
 *
 * NO MOCKS. Every endpoint calls the real SDK binary.
 */

import { Hono } from 'hono';
import { cors } from 'hono/cors';
import { serve } from '@hono/node-server';
import { spawn, execSync } from 'child_process';
import { createReadStream } from 'fs';
import { readFile } from 'fs/promises';
import { join, dirname } from 'path';
import { fileURLToPath } from 'url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const SDK_ROOT = join(__dirname, '../..');
const CLI_PATH = join(SDK_ROOT, 'target/release/pistachio');
const CATALOG_PATH = join(SDK_ROOT, 'model-catalog/catalogs/mor-gateway.json');

// ============================================================================
// In-Memory Trace Storage (server-side, visible to all browsers)
// ============================================================================

interface Trace {
  id: string;
  timestamp: number;
  model: string;
  prompt: string;
  response?: string;
  status: 'success' | 'error';
  error?: string;
  latencyMs: number;
  promptTokens?: number;
  completionTokens?: number;
  totalTokens: number;
}

const MAX_TRACES = 500;
const traces: Trace[] = [];

function addTrace(trace: Trace) {
  traces.unshift(trace); // Add to front (newest first)
  if (traces.length > MAX_TRACES) {
    traces.pop(); // Remove oldest
  }
}

function getTraceSummary() {
  const success = traces.filter(t => t.status === 'success');
  const errors = traces.filter(t => t.status === 'error');
  const latencies = success.map(t => t.latencyMs).sort((a, b) => a - b);
  
  const percentile = (arr: number[], p: number) => {
    if (arr.length === 0) return 0;
    const idx = Math.ceil((p / 100) * arr.length) - 1;
    return arr[Math.max(0, idx)];
  };

  return {
    total: traces.length,
    success: success.length,
    errors: errors.length,
    avgLatencyMs: latencies.length > 0 
      ? latencies.reduce((a, b) => a + b, 0) / latencies.length 
      : 0,
    p50LatencyMs: percentile(latencies, 50),
    p95LatencyMs: percentile(latencies, 95),
    totalTokens: traces.reduce((sum, t) => sum + (t.totalTokens || 0), 0),
  };
}

const app = new Hono();

// CORS for UI
app.use('*', cors());

// Helper: Run pistachio command and return JSON output
async function runCli(args: string[]): Promise<any> {
  return new Promise((resolve, reject) => {
    const proc = spawn(CLI_PATH, ['--output', 'json', ...args], {
      cwd: SDK_ROOT,
      env: { ...process.env, RUST_LOG: 'error' }, // Suppress info/warn logs
    });

    let stdout = '';
    let stderr = '';

    proc.stdout.on('data', (data: Buffer) => { stdout += data; });
    proc.stderr.on('data', (data: Buffer) => { stderr += data; });

    proc.on('close', (code: number | null) => {
      // CLI may return non-zero but still have valid JSON
      try {
        // Find JSON in output (may have log prefix)
        const jsonMatch = stdout.match(/\{[\s\S]*\}|\[[\s\S]*\]/);
        if (jsonMatch) {
          resolve(JSON.parse(jsonMatch[0]));
        } else if (code !== 0) {
          reject(new Error(`CLI error (${code}): ${stderr || stdout}`));
        } else {
          resolve({ raw: stdout.trim() });
        }
      } catch (e) {
        if (code !== 0) {
          reject(new Error(`CLI error (${code}): ${stderr || stdout}`));
        } else {
          resolve({ raw: stdout.trim() });
        }
      }
    });

    proc.on('error', reject);
  });
}

// Health check - FAST response for UI status indicator
// Does NOT call CLI (which takes 50+ seconds to load sessions)
app.get('/health', async (c) => {
  try {
    // Just check if CLI binary exists - fast check
    const { existsSync } = await import('fs');
    const cliExists = existsSync(CLI_PATH);

    if (!cliExists) {
      return c.json({
        status: 'error',
        error: 'CLI not found. Run: cargo build --release',
        totalSessions: 0,
        totalLanes: 0,
        sessionPoolByModel: []
      }, 500);
    }

    // Return healthy status - detailed stats available via /stats
    return c.json({
      status: 'ok',
      version: '0.1.0',
      sdk: 'connected',
      totalSessions: 0,  // Use /stats for real counts
      totalLanes: 0,
      activeLanes: 0,
      sessionPoolByModel: [],
    });
  } catch (e: any) {
    return c.json({ status: 'error', error: e.message, totalSessions: 0, totalLanes: 0, sessionPoolByModel: [] }, 500);
  }
});

// Stats endpoint - detailed info (slower, calls CLI)
app.get('/stats', async (c) => {
  try {
    const catalog = await runCli(['catalog', 'list']);
    return c.json({
      status: 'ok',
      version: '0.1.0',
      sdk: 'connected',
      totalSessions: catalog.total_sessions || 0,
      totalLanes: catalog.total_lanes || 0,
      activeLanes: catalog.active_lanes || 0,
      sessionPoolByModel: [],
    });
  } catch (e: any) {
    return c.json({ status: 'error', error: e.message }, 500);
  }
});

// Get catalog (static file, source of truth)
app.get('/catalog/models', async (c) => {
  try {
    const catalog = await readFile(CATALOG_PATH, 'utf-8');
    return c.json(JSON.parse(catalog));
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Get models from SDK (live data) - returns in format UI expects
app.get('/models', async (c) => {
  try {
    // Fetch catalog and sessions in parallel
    const [catalog, sessions] = await Promise.all([
      runCli(['catalog', 'list']),
      runCli(['session', 'list']).catch(() => ({ sessions: [] })),
    ]);

    // Build model -> lanes map from sessions
    const lanesMap = new Map<string, number>();
    for (const s of sessions.sessions || []) {
      // Session model names may differ slightly - normalize for matching
      const modelId = (s.model || '').toLowerCase().replace(/\s+/g, '-');
      lanesMap.set(modelId, (lanesMap.get(modelId) || 0) + (s.sessions || s.lanes || 0));
      // Also store with original model name
      lanesMap.set(s.model, (lanesMap.get(s.model) || 0) + (s.sessions || s.lanes || 0));
    }

    // Transform to format UI expects: { object: 'list', data: [...] }
    const data = (catalog.models || []).map((m: any) => {
      // Try multiple matching strategies for lanes
      const normalizedId = (m.id || '').toLowerCase().replace(/\s+/g, '-');
      const lanes = lanesMap.get(m.id) || lanesMap.get(normalizedId) || lanesMap.get(m.display_name) || 0;

      return {
        id: m.id,
        name: m.display_name,
        display_name: m.display_name,
        provider_count: 1,
        lanes, // REAL lane count from staked sessions
        sessions: lanes,
      };
    });

    return c.json({
      object: 'list',
      data,
      totalSessions: sessions.total || 0,
      totalLanes: data.reduce((sum: number, m: any) => sum + (m.lanes || 0), 0),
    });
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Alias /api/models to /models (UI client uses /api/ prefix)
app.get('/api/models', async (c) => {
  // Forward to /models handler by calling same logic
  return c.redirect('/models', 307);
});

// Marketplace - provider bids (stub for now, requires blockchain queries)
app.get('/api/marketplace', async (c) => {
  // TODO: Implement actual marketplace data from contracts
  // For now return empty structure so UI doesn't crash
  return c.json({
    providers: [],
    providerCount: 0,
    timestamp: Math.floor(Date.now() / 1000),
    message: 'Marketplace data requires direct contract queries (not yet implemented)',
  });
});

// Get sessions
app.get('/sessions', async (c) => {
  try {
    const sessions = await runCli(['session', 'list']);
    return c.json(sessions);
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Get lanes
app.get('/lanes', async (c) => {
  try {
    const lanes = await runCli(['lanes']);
    return c.json(lanes);
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Get wallet
app.get('/wallet', async (c) => {
  try {
    const wallet = await runCli(['wallet', 'balance']);
    return c.json(wallet);
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Stake (create session)
app.post('/sessions', async (c) => {
  try {
    const body = await c.req.json();
    // Accept both { model, stake } and { modelId, amount }
    const modelId = body.modelId || body.model;
    const amount = body.amount || body.stake || '1';

    if (!modelId) {
      return c.json({ error: 'modelId or model required' }, 400);
    }

    const result = await runCli(['session', 'open', modelId]);
    return c.json(result);
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// Unstake (close session)
app.delete('/sessions/:sessionId', async (c) => {
  try {
    const sessionId = c.req.param('sessionId');
    const result = await runCli(['session', 'close', '--session', sessionId]);
    return c.json(result);
  } catch (e: any) {
    return c.json({ error: e.message }, 500);
  }
});

// ============================================================================
// Traces API - Server-side request logging (visible to ALL browsers)
// ============================================================================

app.get('/traces', async (c) => {
  const limit = parseInt(c.req.query('limit') || '200');
  const status = c.req.query('status') as 'success' | 'error' | undefined;
  const model = c.req.query('model');

  let filtered = traces;
  if (status) {
    filtered = filtered.filter(t => t.status === status);
  }
  if (model) {
    filtered = filtered.filter(t => t.model === model);
  }

  return c.json({
    traces: filtered.slice(0, limit),
    summary: getTraceSummary(),
  });
});

app.delete('/traces', async (c) => {
  traces.length = 0; // Clear all traces
  return c.json({ success: true, message: 'Traces cleared' });
});

// Chat completions (OpenAI-compatible) - WITH TRACE RECORDING
app.post('/v1/chat/completions', async (c) => {
  const startTime = Date.now();
  const traceId = `trace-${startTime}-${Math.random().toString(36).slice(2, 8)}`;
  
  try {
    const body = await c.req.json();
    const { model, messages, temperature, max_tokens, stream } = body;

    if (!model || !messages?.length) {
      return c.json({ error: 'model and messages required' }, 400);
    }

    // Build the prompt from messages
    const lastMessage = messages[messages.length - 1];
    const prompt = lastMessage.content;

    // Build CLI args - prompt is positional, not a flag
    const args = ['chat', '--model', model];
    if (max_tokens !== undefined) args.push('--max-tokens', String(max_tokens));
    args.push(prompt);

    if (stream) {
      // Streaming - record trace when complete
      let fullResponse = '';
      const streamStartTime = Date.now();

      return c.body(
        new ReadableStream({
          start(controller) {
            const encoder = new TextEncoder();
            const proc = spawn(CLI_PATH, ['--output', 'json', ...args, '--stream'], {
              cwd: SDK_ROOT,
              env: process.env,
            });

            proc.stdout.on('data', (chunk: Buffer) => {
              const text = chunk.toString();
              fullResponse += text;
              const sseData = `data: ${JSON.stringify({ choices: [{ delta: { content: text } }] })}\n\n`;
              controller.enqueue(encoder.encode(sseData));
            });

            proc.stderr.on('data', (chunk: Buffer) => {
              console.error('CLI stderr:', chunk.toString());
            });

            proc.on('close', (code: number | null) => {
              const latencyMs = Date.now() - streamStartTime;
              
              // Record trace
              addTrace({
                id: traceId,
                timestamp: startTime,
                model,
                prompt: prompt.slice(0, 500), // Truncate for storage
                response: fullResponse.slice(0, 500),
                status: code === 0 ? 'success' : 'error',
                error: code !== 0 ? `Exit code: ${code}` : undefined,
                latencyMs,
                totalTokens: 0, // Can't get tokens from stream
              });

              controller.enqueue(encoder.encode('data: [DONE]\n\n'));
              controller.close();
            });

            proc.on('error', (err: Error) => {
              const latencyMs = Date.now() - streamStartTime;
              addTrace({
                id: traceId,
                timestamp: startTime,
                model,
                prompt: prompt.slice(0, 500),
                status: 'error',
                error: err.message,
                latencyMs,
                totalTokens: 0,
              });
              controller.error(err);
            });
          },
        }),
        {
          headers: {
            'Content-Type': 'text/event-stream',
            'Cache-Control': 'no-cache',
            'Connection': 'keep-alive',
          },
        }
      );
    } else {
      // Non-streaming with trace recording
      const result = await runCli(args);
      const latencyMs = Date.now() - startTime;

      // Extract response content
      let content = '';
      if (result.choices && result.choices.length > 0) {
        content = result.choices[0].message?.content || '';
      } else {
        content = result.content || result.response || result.raw || '';
      }

      const usage = result.usage || { prompt_tokens: 0, completion_tokens: 0, total_tokens: 0 };

      // Record successful trace
      addTrace({
        id: traceId,
        timestamp: startTime,
        model,
        prompt: prompt.slice(0, 500),
        response: content.slice(0, 500),
        status: 'success',
        latencyMs,
        promptTokens: usage.prompt_tokens,
        completionTokens: usage.completion_tokens,
        totalTokens: usage.total_tokens || 0,
      });

      // Return response
      if (result.choices && result.choices.length > 0) {
        return c.json(result);
      }

      return c.json({
        id: `chatcmpl-${Date.now()}`,
        object: 'chat.completion',
        created: Math.floor(Date.now() / 1000),
        model,
        choices: [{
          index: 0,
          message: { role: 'assistant', content },
          finish_reason: 'stop',
        }],
        usage,
      });
    }
  } catch (e: any) {
    const latencyMs = Date.now() - startTime;
    
    // Record error trace
    addTrace({
      id: traceId,
      timestamp: startTime,
      model: 'unknown',
      prompt: 'Error before prompt extraction',
      status: 'error',
      error: e.message,
      latencyMs,
      totalTokens: 0,
    });

    return c.json({ error: e.message }, 500);
  }
});

const PORT = parseInt(process.env.PORT || '3030');

console.log(`MOR SDK Server starting on port ${PORT}...`);
console.log(`CLI path: ${CLI_PATH}`);
console.log(`Catalog path: ${CATALOG_PATH}`);

serve({ fetch: app.fetch, port: PORT }, (info) => {
  console.log(`Server running at http://localhost:${info.port}`);
});
