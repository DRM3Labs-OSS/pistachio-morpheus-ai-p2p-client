# Operator Guides

Procedures for hosted or gateway-mode operators.

Gateway mode runs the server API-only with bearer-token auth:

```bash
GATEWAY_REQUIRE_AUTH=true pistachio gateway --api-key pst_...
```

- **API keys** are managed via the `pistachio keys` CLI and the `/admin/api/keys`
  routes, backed by the SQLite keystore at `~/.pistachio/keys.db`. Key format is
  `pst_` + 24 hex chars. See [../../security/README.md](../../security/README.md)
  for the keystore's current plaintext-storage caveat.
- **Authentication** behavior (local vs gateway) is covered in
  [../users/authentication.md](../users/authentication.md).
