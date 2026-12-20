# Security Policy

## Supported versions

Only the latest released version of Pistachio is supported with security fixes.

## Reporting a vulnerability

Please report security issues privately. Do **not** open a public GitHub issue
for a vulnerability.

Email **support@drm3.io** with a description of the issue, steps to reproduce,
and any relevant impact assessment. We will acknowledge your report and work
with you on a fix and coordinated disclosure.

Pistachio handles wallet private keys and signs on-chain transactions, so we
take key-handling, signing, and RPC/provider-trust issues especially seriously.

## Cross-site requests to the local server

Pistachio listens on `localhost`, and any web page you visit can send a request
there. Since v0.33.0 the admin doors that move the wallet (set or clear the
wallet key, open or close sessions, withdraw stakes, start the plan loop) refuse
a request that comes from another site or lacks the `X-Pistachio-CSRF` token.
The token is made fresh each time the server starts and only the dashboard's own
origin can read it. The full list of doors and the rules are in
[docs/security/threat-model.md](docs/security/threat-model.md). A way past this
guard is a vulnerability; please report it as above.
