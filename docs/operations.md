# Deployment, security and support

## Delivery profiles

| Profile | Stack | When to use it |
| --- | --- | --- |
| Local/desktop/LAN | Desktop bundle, local services or Compose. Store data and recovery keys according to project policy. For LAN, check TLS, authorization and device reconnection | An offline inventory app can run on a single device or sync over a LAN. Evaluate public access separately |
| VPS | Linux, Docker Compose, Caddy TLS, private app and DB network, managed volumes, separate deploy identity and registry. Off-host backup and external smoke test | For a small service when the owner accepts single-host failure and tested RPO/RTO meet requirements. Document how to restore service on a fresh host. [Compose in production](https://docs.docker.com/compose/how-tos/production/) |
| AWS | IaC, ECR, ECS/Fargate for HTTP and workers, RDS PostgreSQL, S3, ALB/ACM for HTTPS, Secrets Manager and CloudWatch. Private networks and scoped task roles. Separate GPU or heavy job profiles as needed | For managed recovery, isolation, availability or independent scaling. GitHub Actions uses short-lived OIDC credentials scoped to repository and environment. [GitHub Actions OIDC in AWS](https://docs.github.com/en/actions/how-tos/secure-your-work/security-harden-deployments/oidc-in-aws) · [ECS rollback](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/deployment-circuit-breaker.html) |

Record region and data requirements, budget, load, on-call owner, applicable SLO, tolerated data loss (RPO) and recovery time (RTO). For Windows, macOS and mobile clients, define platform CI, signing, update channel and smoke on the target OS. Justify Kubernetes, multi-region and separate queues on a project basis.

## Checks from PR to release

| Stage | Checks | Evidence |
| --- | --- | --- |
| PR | Format, lint, types, architecture boundaries, product unit and contract tests and Graphify validation of change artifacts. Integration tests when DB, API, auth, sync or queues change. Dependency vulnerabilities, secret leaks and selected images | Record results for the exact candidate. Keep customer data out of fixtures and use live providers only in explicit canaries |
| Build | After required checks, build immutable artifacts from pinned sources and dependencies. Generate an SBOM and link the digest to Git SHA and CI run. Verify provenance for critical releases | Record versions, digest, Git SHA, migrations and CI links. [GitHub artifact attestations](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) |
| Staging | Deploy the same digest. Verify migration on realistic sanitized fixtures, readiness, the key scenario and compatibility with current clients | Save smoke, scenario and migration results, previous digest and target digest |
| Production | Protected environment, dedicated role and one active deploy. Use the approved pipeline and run readiness checks and external smoke. On failure, stop promotion and follow the runbook | Record environment, initiator, time, digest, SHA, migration and smoke status and prescribed recovery |

Run migrations in a dedicated process with locking, execution history and separate permissions. For compatible changes, use `expand → deploy → contract` and test the old app against the expanded schema. To roll back the app, restore the prior digest. For incompatible or destructive changes, rehearse roll-forward or data restore against agreed RPO/RTO. The VPS runbook names volumes, config, previous digest and smoke order. AWS ECS rollback can restore the prior successful deployment. Use a separate runbook for restoring data. [ECS deployment circuit breaker](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/deployment-circuit-breaker.html)

## Security baseline

| Boundary | Rule and verification |
| --- | --- |
| Identity and data | Authorize every read and write on the server. Scope objects, caches, search and job payloads to owner or tenant. Contract tests cover another user's object and missing permission. Desktop IPC restricts commands and paths with scoped capabilities and CSP |
| External inputs | Treat webhooks, files, URLs and provider output as untrusted. Validate schemas, sizes, webhook authenticity, retries and timeouts. Limit network access and resources for media workers. Store idempotency keys for job retries |
| Secrets and environments | Keep examples and secret store references in Git. Use private databases, least privilege, separate runtime, migrate and deploy identities and isolated staging and production. Pin CI actions and dependencies. Release with a trusted workflow and environment |
| Logs and AI | Use structured request, job and release IDs. Remove secrets and sensitive content. Record applicable identities, provenance and costs. Validate model output before writing. Constrain tool permissions and spending in the runtime |
| Agent tools | Check provenance and executable skill content. Index authorized inputs locally. Isolate fixtures from production data and credentials. Tie evidence and claims to the version |

When adding a surface, identity, class of data or provider, document assets, entry points and trust boundaries in design. Pick relevant web/API ASVS requirements and record a check or evidence and the owner of any fix. [OWASP ASVS](https://asvs.owasp.org/) · [Tauri security](https://v2.tauri.app/security/)

## Support and recovery

- **Observability.** Track readiness, liveness, external smoke, error rate, latency, saturation and backup age. For queues, add lag, retries and dead letters. For AI, track cost and budget. Alerts name an owner and first action.
- **Backups.** Store encrypted copies of databases, durable objects and essential configuration outside the primary failure domain. Document key storage, retention and backup access. Verify that VPS configuration can be recovered after host loss.
- **Restore rehearsal.** Restore into a clean machine or new environment. Check data and object integrity, client access and the main scenario. Measure RPO/RTO and record the outcome and next rehearsal date. Rehearse before opening to external users, then on schedule and after major schema, key or storage changes.
- **Incidents.** Identify impact and affected release, limit further changes, roll back or restore, then check smoke and data. Record results, cause, owner and regression check. Address recurring instruction or check failures in the [harness evolution cycle](harness.md#walk-test-and-harness-evolution).

## Broccoli self-hosted profiles

| Profile | vCPU | RAM | SSD | Use |
| --- | --- | --- | --- | --- |
| minimal | 1–2 | 2 GB | 30 GB | Small service |
| standard | 2 | 4 GB | 60 GB | Typical product, external LLMs, small RAG, bots and MCP |
| multi-product | 4 | 8 GB | 120 GB | Multiple isolated products on one host |
| growth | 8 | 16 GB | 250 GB | Growing load |
| workers | Measure | Measure | Measure | Video, bulk indexing, local inference and media jobs |

These sizes are targets to verify. Start with Compose, Caddy, Rust and PostgreSQL with pgvector if needed. Serve web assets as static files. Use Rauthy for login and Umami for analytics. Share Gatus and Restic when access is separated.

For standard, measure idle after warmup, then run k6 with a fixed corpus and concurrency. Record CPU, backend RSS, container and host RAM, p95, errors, duration, SHA, digest, limits and external call cost. Rerun on the same host. Targets are idle backend up to 100 MB, idle infrastructure up to 2 GB, base load up to 3 GB and at most five persistent containers. The core should run without GPU, paid SaaS, a separate AI service or vector database. Measure heavy workloads separately.

## Additional checks when extending the template

| Change | Required evidence for the affected risk |
| --- | --- |
| Dependencies and licenses | cargo-deny, cargo-machete, pnpm audit, Knip, secret and image checks |
| Boundaries and data | Module import checks, OpenAPI diff against the previous release, PostgreSQL Testcontainers and migration checks |
| UI and native | Storybook, Playwright visual comparisons, keyboard and Maestro on target devices |
| AI and search | Golden cases, Recall@K, MRR, accurate citations, user isolation, price/token limits and exhausted budgets |
| Load and release | k6 and container metrics, component failure, backup and restore on a clean host |

Starter CI covers the working slice. When adding a module, add checks to check:ci or a required job and document the exact command in the profile.
