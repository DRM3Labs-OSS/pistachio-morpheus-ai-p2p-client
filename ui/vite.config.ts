import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import path from 'path'
import fs from 'fs'

import { cloudflare } from "@cloudflare/vite-plugin";

// Read version from Cargo.toml at build time (graceful if not found, e.g. Docker UI stage)
let APP_VERSION = 'unknown';
try {
  const cargoToml = fs.readFileSync(path.resolve(__dirname, '../Cargo.toml'), 'utf-8');
  const versionMatch = cargoToml.match(/^version\s*=\s*"(.+?)"/m);
  if (versionMatch) APP_VERSION = versionMatch[1];
} catch {}

// MOR Staked Access UI
// Proxies API requests to the Rust SDK server
export default defineConfig({
  define: {
    __APP_VERSION__: JSON.stringify(APP_VERSION),
  },
  plugins: [react(), // Serve the model catalog directly
  {
    name: 'serve-catalog',
    configureServer(server) {
      server.middlewares.use('/catalog/models', (_req, res) => {
        const catalogPath = path.resolve(__dirname, '../model-catalog/catalogs/morpheus-models.json');
        try {
          const data = fs.readFileSync(catalogPath, 'utf-8');
          res.setHeader('Content-Type', 'application/json');
          res.end(data);
        } catch (e) {
          res.statusCode = 500;
          res.end(JSON.stringify({ error: 'Catalog not found' }));
        }
      });
    },
  }, cloudflare()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  server: {
    port: 3031,
    strictPort: true,
    proxy: {
      '/admin/api': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        configure: (proxy) => {
          proxy.on('proxyRes', (proxyRes) => {
            if (proxyRes.headers['content-type']?.includes('text/event-stream')) {
              proxyRes.headers['cache-control'] = 'no-cache';
              proxyRes.headers['connection'] = 'keep-alive';
            }
          });
        },
      },
      '/admin/ws': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        ws: true,
      },
      '/admin/catalog': {
        target: 'http://localhost:19377',
        changeOrigin: true,
      },
      '/inference': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        bypass: (req) => (req.headers.accept?.includes('text/html') ? req.url : undefined),
      },
      '/api': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        configure: (proxy) => {
          proxy.on('proxyRes', (proxyRes) => {
            if (proxyRes.headers['content-type']?.includes('text/event-stream')) {
              proxyRes.headers['cache-control'] = 'no-cache';
              proxyRes.headers['connection'] = 'keep-alive';
            }
          });
        },
      },
      // Rust SDK HTTP API endpoints
      '/v1': {
        target: 'http://localhost:19377',
        changeOrigin: true,
      },
      '/models': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        // Don't proxy if browser is requesting HTML (SPA navigation)
        bypass: (req) => (req.headers.accept?.includes('text/html') ? req.url : undefined),
      },
      '/sessions': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        // Don't proxy if browser is requesting HTML (SPA navigation)
        bypass: (req) => (req.headers.accept?.includes('text/html') ? req.url : undefined),
      },
      '/lanes': {
        target: 'http://localhost:19377',
        changeOrigin: true,
      },
      '/wallet': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        // Don't proxy if browser is requesting HTML (SPA navigation)
        bypass: (req) => (req.headers.accept?.includes('text/html') ? req.url : undefined),
      },
      '/health': {
        target: 'http://localhost:19377',
        changeOrigin: true,
      },
      '/ws': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        ws: true,
      },
      '/traces': {
        target: 'http://localhost:19377',
        changeOrigin: true,
        // Don't proxy if browser is requesting HTML (SPA navigation)
        bypass: (req) => (req.headers.accept?.includes('text/html') ? req.url : undefined),
      },
    },
  },
})