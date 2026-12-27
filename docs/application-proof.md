# Application acceptance

When the product has a start, dev, API, preview, desktop, Electron, Tauri or serve command, application changes require a fresh launch probe. This includes adopted npm applications. For a different launcher add `.broccoli/application.json`. A project can require checks on stateful recovery and live providers by declaring them in this file.

```json
{"version":1,"recovery":["data","background"],"real":["publisher"]}
```

For a task-specific dependency add a line such as `Required real integration: publisher` in the approved proposal. Use one lowercase slug per line. A candidate retains the baseline requirements. A declaration gives no authority to make a paid or external call. If authorization or access is missing, record `unverified` and the reason. The task stays blocked when the provider is required.

The project's real check launches the candidate, runs a local smoke journey, inspects logs, tests recovery and writes `application-proof.v1.json` in the fresh `BROCCOLI_EVIDENCE_DIR`. Set revision to the exact `BROCCOLI_CANDIDATE` value. Write public summaries with no user data, credentials, raw provider output or log contents.

```json
{
  "version": 1,
  "revision": "replace-with-current-candidate",
  "startup": {"ready": true, "status": 200},
  "smoke": {"action": "Reopen saved draft", "observed": "Draft title persisted", "passed": true},
  "logs": {"source": "Browser and backend logs", "errors": 0},
  "recovery": {"failed": 0, "data": {"expected": 2, "restored": 2}, "background": {"expected": 1, "completed": 1}},
  "integrations": [
    {"name": "publisher", "mode": "unverified", "reason": "External call lacks approval"},
    {"name": "mailer", "mode": "stub", "observed": "Fixture recorded one email"},
    {"name": "api", "mode": "real", "passed": true, "observed": "Local service returned the persisted draft"}
  ]
}
```

This example blocks the required publisher. Replace the unverified entry only after a permitted live probe observes its downstream effect. For recovery seed nonempty synthetic data, interrupt work, restart the application and count recovered records and completed jobs. Neither count may conceal any failed operation. Use `"not-applicable"` only for a capability the application does not implement. The generated starter is stateless and has no job queue. Replace its probe when adopting a stateful service. Verification trusts the project's instrumented checks. Review the probe against the actual product, logs and provider boundary.

For Playwright, pipe server stdout and stderr as in the generated configuration. The runner monitors both streams for `[WebServer]` panic and unhandled exception messages and recovery records such as `recovery {"failed":3}`. They fail the check even if browser assertions pass. The report retains the error category and count. Test titles outside server output cannot trigger this check. Applications with separate process logs must still inspect them in the probe and include any unexpected errors in the log count.
