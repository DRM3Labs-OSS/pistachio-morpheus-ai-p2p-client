# Pistachio Model Catalog

Pistachio's own static metadata for Morpheus models.

This is not a registry for any wider ecosystem. It is the small, static metadata set that Pistachio ships with: model ids, display names, context and output limits, capabilities, and tiers. It is embedded into the Pistachio binary at build time (via `include_str!`) and served at `/models`.

This folder is not the source of truth for runtime provider health, live lane counts, or current session availability. Runtime state comes from Pistachio at request time and is merged into `/admin/api/models`. Runtime-looking fields (`status`, `lanes`, `lastVerified`, `testResults`) were removed from the JSON in the v0.11.19 catalog cleanup; the schema rejects them. Do not add behavior that depends on those fields.

## Files

| Path | Purpose |
|---|---|
| `catalogs/morpheus-models.json` | Static model list for Morpheus models. |
| `schema/catalog.schema.json` | JSON schema used by the local validator. |
| `scripts/validate.ts` | Validates catalog shape against the schema. |
| `scripts/verify-catalog.ts` | Probes models against a running server and prints results. |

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

Those are runtime observations. Pistachio surfaces them through merged API responses, not hardcoded JSON.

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

Treat probe output as evidence for a manual edit, not as automatic catalog truth.
