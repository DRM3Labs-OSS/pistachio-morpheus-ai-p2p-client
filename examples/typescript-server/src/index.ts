/**
 * Example Express server using Rusty MOR SDK
 *
 * OpenAI-compatible API for Morpheus staked inference.
 * Self-contained - no external proxy, no Go code.
 */

import express, { Request, Response } from 'express';
import { createRequire } from 'module';

// Native module requires CommonJS import
const require = createRequire(import.meta.url);
const morSdk = require('@rusty-mor/sdk');

const app = express();
app.use(express.json());

const PORT = process.env.PORT || 3000;

// ============================================================================
// Trace System
// ============================================================================

interface Trace {
  id: string;
  timestamp: number;
  model: string;
  prompt: string;
  promptTokens: number;
  completionTokens: number;
  totalTokens: number;
  latencyMs: number;
  status: 'success' | 'error';
  error?: string;
  streaming: boolean;
  finishReason?: string;
}

const MAX_TRACES = 500;
const traces: Trace[] = [];

function addTrace(trace: Trace) {
  traces.unshift(trace);
  if (traces.length > MAX_TRACES) {
    traces.pop();
  }
}

// Initialize SDK on startup
async function initSdk() {
  console.log('Initializing Rusty MOR SDK...');
  await morSdk.init();
  console.log(`SDK version: ${morSdk.version()}`);
}

// ============================================================================
// Models API
// ============================================================================

/**
 * GET /models
 * List available models (OpenAI-compatible)
 */
app.get('/models', async (_req: Request, res: Response) => {
  try {
    const catalog = await morSdk.getModels();

    // OpenAI-compatible format
    const models = catalog.models.map((m: { id: string; name: string; providerCount: number }) => ({
      id: m.id,
      name: m.name,
      provider_count: m.providerCount,
      object: 'model',
    }));

    res.json({
      object: 'list',
      data: models,
    });
  } catch (error) {
    res.status(500).json({ error: String(error) });
  }
});

// ============================================================================
// Chat Completions API (OpenAI-compatible)
// ============================================================================

interface ChatMessage {
  role: 'system' | 'user' | 'assistant';
  content: string;
}

interface ChatCompletionRequest {
  model: string;
  messages: ChatMessage[];
  max_tokens?: number;
  temperature?: number;
  stream?: boolean;
}

/**
 * POST /v1/chat/completions
 * OpenAI-compatible chat completions
 */
app.post('/v1/chat/completions', async (req: Request, res: Response) => {
  try {
    const body = req.body as ChatCompletionRequest;

    if (!body.model || !body.messages) {
      res.status(400).json({ error: 'model and messages required' });
      return;
    }

    // Real streaming via Rust SDK
    if (body.stream) {
      res.setHeader('Content-Type', 'text/event-stream');
      res.setHeader('Cache-Control', 'no-cache');
      res.setHeader('Connection', 'keep-alive');

      const created = Math.floor(Date.now() / 1000);

      try {
        await morSdk.chatStream(
          {
            model: body.model,
            messages: body.messages.map((m) => ({
              role: m.role,
              content: m.content,
            })),
            maxTokens: body.max_tokens,
            temperature: body.temperature,
            stream: true,
          },
          (err: Error | null, chunk: { id: string; model: string; content?: string; role?: string; finishReason?: string } | null) => {
            if (err) {
              res.write(`data: ${JSON.stringify({ error: String(err) })}\n\n`);
              res.end();
              return;
            }

            if (!chunk) {
              return;
            }

            // Build OpenAI-compatible SSE chunk
            const delta: { content?: string; role?: string } = {};
            if (chunk.content) delta.content = chunk.content;
            if (chunk.role) delta.role = chunk.role;

            const data = {
              id: chunk.id,
              object: 'chat.completion.chunk',
              created,
              model: chunk.model || body.model,
              choices: [{
                index: 0,
                delta,
                finish_reason: chunk.finishReason || null,
              }],
            };
            res.write(`data: ${JSON.stringify(data)}\n\n`);

            // Send done if finish_reason present
            if (chunk.finishReason) {
              res.write('data: [DONE]\n\n');
              res.end();
            }
          }
        );
      } catch (streamError) {
        res.write(`data: ${JSON.stringify({ error: String(streamError) })}\n\n`);
        res.end();
      }
      return;
    }

    const startTime = Date.now();
    const traceId = `trace-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    const userPrompt = body.messages.find(m => m.role === 'user')?.content || '';

    try {
      const response = await morSdk.chat({
        model: body.model,
        messages: body.messages.map((m) => ({
          role: m.role,
          content: m.content,
        })),
        maxTokens: body.max_tokens,
        temperature: body.temperature,
        stream: false,
      });

      const latencyMs = Date.now() - startTime;

      // Record trace
      addTrace({
        id: traceId,
        timestamp: startTime,
        model: body.model,
        prompt: userPrompt.slice(0, 200), // Truncate for storage
        promptTokens: response.usage?.promptTokens || 0,
        completionTokens: response.usage?.completionTokens || 0,
        totalTokens: response.usage?.totalTokens || 0,
        latencyMs,
        status: 'success',
        streaming: false,
        finishReason: response.choices?.[0]?.finishReason || 'stop',
      });

      // OpenAI-compatible response format
      res.json({
        id: response.id,
        object: 'chat.completion',
        created: Math.floor(Date.now() / 1000),
        model: response.model,
        choices: response.choices.map((c: { index: number; message: { role: string; content: string }; finishReason?: string }) => ({
          index: c.index,
          message: {
            role: c.message.role,
            content: c.message.content,
          },
          finish_reason: c.finishReason || 'stop',
        })),
        usage: response.usage
          ? {
              prompt_tokens: response.usage.promptTokens,
              completion_tokens: response.usage.completionTokens,
              total_tokens: response.usage.totalTokens,
            }
          : undefined,
      });
    } catch (chatError) {
      const latencyMs = Date.now() - startTime;

      // Record error trace
      addTrace({
        id: traceId,
        timestamp: startTime,
        model: body.model,
        prompt: userPrompt.slice(0, 200),
        promptTokens: 0,
        completionTokens: 0,
        totalTokens: 0,
        latencyMs,
        status: 'error',
        error: String(chatError),
        streaming: false,
      });

      throw chatError;
    }
  } catch (error) {
    res.status(500).json({ error: String(error) });
  }
});

// ============================================================================
// Sessions API
// ============================================================================

/**
 * GET /sessions
 * List active sessions (stakes)
 */
app.get('/sessions', async (_req: Request, res: Response) => {
  try {
    const sessions = await morSdk.getSessions();
    res.json({
      sessions: sessions.map((s: { model: string; count: number }) => ({
        model: s.model,
        count: s.count,
      })),
      total: sessions.reduce((sum: number, s: { count: number }) => sum + s.count, 0),
    });
  } catch (error) {
    res.status(500).json({ error: String(error) });
  }
});

/**
 * POST /sessions
 * Create a new session (stake MOR for a model)
 * NOTE: Not yet implemented - requires blockchain transaction
 */
app.post('/sessions', async (req: Request, res: Response) => {
  const { model, stake } = req.body;

  // TODO: Implement actual staking via SDK
  // This requires:
  // 1. MOR token approval to the diamond contract
  // 2. Calling openSession on the diamond contract
  // 3. Waiting for transaction confirmation

  res.status(501).json({
    error: 'Session creation not yet implemented in SDK',
    message: `To stake ${stake || 1} MOR for ${model}, use the CLI: morpheus-ai session open ${model}`,
    model,
    stake: stake || '1',
  });
});

/**
 * DELETE /sessions/:id
 * Close a session (unstake MOR)
 * NOTE: Not yet implemented - requires blockchain transaction
 */
app.delete('/sessions/:id', async (req: Request, res: Response) => {
  const { id } = req.params;

  res.status(501).json({
    error: 'Session closing not yet implemented in SDK',
    message: `To close session ${id}, use the CLI: morpheus-ai session close ${id}`,
    sessionId: id,
  });
});

// ============================================================================
// Lanes API
// ============================================================================

/**
 * GET /lanes
 * Get lane statistics (concurrency)
 */
app.get('/lanes', async (_req: Request, res: Response) => {
  try {
    const lanes = await morSdk.getLanes();
    res.json({
      active: lanes.active,
      max: lanes.max,
      available_models: lanes.availableModels,
    });
  } catch (error) {
    res.status(500).json({ error: String(error) });
  }
});

// ============================================================================
// Wallet API
// ============================================================================

/**
 * GET /wallet
 * Get wallet balance
 */
app.get('/wallet', async (_req: Request, res: Response) => {
  try {
    const balance = await morSdk.getWalletBalance();
    res.json({
      address: balance.address,
      eth: balance.eth,
      mor: balance.mor,
      mor_staked: balance.morStaked,
    });
  } catch (error) {
    res.status(500).json({ error: String(error) });
  }
});

// ============================================================================
// Traces API
// ============================================================================

/**
 * GET /traces
 * Get recent request traces
 */
app.get('/traces', (req: Request, res: Response) => {
  const limit = Math.min(parseInt(req.query.limit as string) || 100, MAX_TRACES);
  const status = req.query.status as 'success' | 'error' | undefined;
  const model = req.query.model as string | undefined;

  let filtered = traces;

  if (status) {
    filtered = filtered.filter(t => t.status === status);
  }
  if (model) {
    filtered = filtered.filter(t => t.model === model);
  }

  const result = filtered.slice(0, limit);

  // Calculate summary stats
  const successTraces = result.filter(t => t.status === 'success');
  const errorTraces = result.filter(t => t.status === 'error');
  const latencies = successTraces.map(t => t.latencyMs).sort((a, b) => a - b);

  res.json({
    traces: result,
    summary: {
      total: result.length,
      success: successTraces.length,
      errors: errorTraces.length,
      avgLatencyMs: latencies.length > 0 ? latencies.reduce((a, b) => a + b, 0) / latencies.length : 0,
      p50LatencyMs: latencies.length > 0 ? latencies[Math.floor(latencies.length * 0.5)] : 0,
      p95LatencyMs: latencies.length > 0 ? latencies[Math.floor(latencies.length * 0.95)] : 0,
      totalTokens: result.reduce((sum, t) => sum + t.totalTokens, 0),
    },
  });
});

/**
 * DELETE /traces
 * Clear all traces
 */
app.delete('/traces', (_req: Request, res: Response) => {
  traces.length = 0;
  res.json({ success: true });
});

// ============================================================================
// Health / Info
// ============================================================================

/**
 * GET /health
 * Health check
 */
app.get('/health', (_req: Request, res: Response) => {
  res.json({ status: 'ok', version: morSdk.version() });
});

/**
 * GET /
 * API info
 */
app.get('/', (_req: Request, res: Response) => {
  res.json({
    name: 'Rusty MOR SDK Example Server',
    version: morSdk.version(),
    endpoints: {
      models: 'GET /models',
      chat: 'POST /v1/chat/completions',
      sessions: 'GET /sessions',
      lanes: 'GET /lanes',
      wallet: 'GET /wallet',
      health: 'GET /health',
    },
  });
});

// ============================================================================
// Start Server
// ============================================================================

initSdk()
  .then(() => {
    app.listen(PORT, () => {
      console.log(`Server running on http://localhost:${PORT}`);
      console.log('');
      console.log('Endpoints:');
      console.log(`  GET  /models              - List available models`);
      console.log(`  POST /v1/chat/completions - OpenAI-compatible chat`);
      console.log(`  GET  /sessions            - List active sessions`);
      console.log(`  GET  /lanes               - Lane statistics`);
      console.log(`  GET  /wallet              - Wallet balance`);
      console.log(`  GET  /health              - Health check`);
    });
  })
  .catch((err) => {
    console.error('Failed to initialize SDK:', err);
    process.exit(1);
  });
