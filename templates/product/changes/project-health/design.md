# Health check

Implement the [proposal](proposal.md) with a GET request to `/api/health`. Require a successful HTTP response, `ok: true` and the configured product identifier. Bound the wait to five seconds. Treat a network failure or invalid body as unavailable. Test matching and mismatched responses in the client.
