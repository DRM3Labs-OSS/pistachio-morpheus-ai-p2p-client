# DRM3 Model Catalog

Static model metadata used by Pistachio.

This folder is not the source of truth for runtime provider health, live lane counts, or current session availability. Runtime state comes from Pistachio and Cashew at request time. The current JSON still contains some legacy runtime-looking fields (`status`, `lanes`, `lastVerified`, `testResults`) until the v0.11.19 catalog cleanup lands; do not add new behavior that depends on those fields.

## Files

| Path | Purpose |
|---|---|
| `catalogs/mor-gateway.json` | Static model list for the Morpheus gateway provider. |
| `schema/catalog.schema.json` | JSON schema used by the local validator. |
| `scripts/validate.ts` | Validates catalog shape. |
| `scripts/verify-catalog.ts` | Probes models and emits a report. |
| `viewer/` | Static catalog viewer for maintainers. |

## What Belongs Here

- Model id used by API requests.
- Display name.
- Family / size / context / output limits.
- Static capabilities and modes.
- Permanent annotations, such as deprecated or permanently hidden models.

## What Does Not Belong Here

- Live lane counts.
- Provider online/offline state.
- Temporary degradation.
- Probe results that expire.
- Wallet-specific session availability.

Those are runtime observations. Pistachio should expose them through merged API responses, not hardcoded JSON.

## Commands

```bash
cd model-catalog
bun install
bun run validate
```

To probe models against a running Pistachio server:

```bash
SDK_URL=http://localhost:19377 bun run verify
```

Review the generated report before applying any changes. Treat probe output as evidence, not as automatic catalog truth.

## Active Cleanup

The static/runtime split is tracked in:

[`docs/roadmap/active/pistachio-v0.11.19-catalog-cleanup.md`](../docs/roadmap/active/pistachio-v0.11.19-catalog-cleanup.md)
