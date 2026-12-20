---
name: broccoli-agent-reach
description: Search and read public web and platform sources using connected search tools and public Agent Reach channels when available.
license: MIT
metadata:
  parent: agent-reach
---

# Find and read public sources

Write the research question, topic aliases, source types and date range. Use available public search and website tools first. They may already provide the relevant repositories, release notes, forum threads, public comments, captions, transcripts, public job listings or published market data.

## Use an available Agent Reach integration

1. Check for an authorized Agent Reach connector and its advertised public search and read operations. Select the operation based on which part of the source is missing. Use the connected tool schema to confirm channel and operation support.
2. If a separate Agent Reach CLI is already configured for public-only access, discover available actions with `agent-reach channels`. Use only documented invocations that explicitly constrain reads to `--backend public-web`. Skip channels whose public-only behavior cannot be verified.
3. Open primary sources for material claims. Track the URL, title, platform, publication and retrieval dates, supported claim and coverage gaps. Distinguish an excerpt from a full post, a comment count from comment text, and caption availability from the transcript. Check current or high-stakes claims against an authoritative source.

The pinned CLI declares a public backend for Reddit search and post reads. Replace `$public_post_url` with a public Reddit post URL found in the search results.

```sh
agent-reach reddit search "offline RSS readers" --limit 5 --backend public-web
agent-reach reddit read "$public_post_url" --backend public-web
```

Keep research read-only. Use public queries without workspace or personal data. Do not post, log in, import cookies, use private sessions, or connect to the user's browser. Stop requests to a source on access challenges or rate limits and preserve existing findings. Record a missing connector, channel, login requirement, or incomplete response as a limitation. If the requested connector is unavailable, continue with ordinary public sources.

## Report the findings

Return a brief answer with dated source links, a statement of coverage, and unresolved questions. Cite the original source where available. To compare product candidates, pass the shortlist and evidence to [broccoli-rea](../broccoli-rea/SKILL.md).

Installation, account linking, updates and removal are separate operations. Consult the pinned upstream instructions for an explicit operator request.

## Provenance

Adapted from [agent-reach](https://github.com/Panniantong/Agent-Reach/blob/3bf3f00078d32d023b3ee150906e7cd006312e8a/agent_reach/skill/SKILL.md) from Agent Reach. [MIT](../../licenses/Panniantong.md)
