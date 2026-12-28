#!/bin/sh
if [ "$*" = "ci --no-audit --no-fund" ]; then exit 0; fi
[ "$*" = "run check:ci" ] || exit 1
for name in Artifacts Roadmap test; do
  echo "{\"name\":\"$name\",\"durationMs\":1,\"status\":\"passed\"}"
done > "$BROCCOLI_CHECK_TIMINGS_FILE"
