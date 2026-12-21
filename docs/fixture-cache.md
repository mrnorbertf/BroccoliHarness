# Synthetic fixture inputs

Use `syntheticFixture` from `.agents/scripts/fixture-cache.mjs` only for small, deterministic synthetic input bytes. Each call returns a detached writable Buffer. Create a new temporary directory for each run and write that buffer there.

```js
const recipe = JSON.stringify(["tone-v1", encoderVersion, sampleRate, duration]);
const bytes = await syntheticFixture(privateCache, recipe, async () =>
  encodeSyntheticTone(sampleRate, duration),
);
await writeFile(join(runDirectory, "tone.wav"), bytes);
```

Include every relevant source digest, captured parameter, helper revision and tool version in the recipe. The key also includes the generator function text. Use a private local directory outside tracked files. Only trusted code may write there. The checksum detects accidental corruption and cannot authenticate an untrusted writer. Concurrent misses may repeat generation. Atomic replacement keeps partially written entries invisible. Remove the directory between runs to reclaim space.

Keep private data, mutable project state, test outputs and verification results out of the cache. Run all assertions and verification gates on every attempt. Omit the wrapper to disable reuse.

Use an owner-only directory (0700) under trusted parents. Entries are owner-readable (0400). Unsupported permissions, symlinked roots or entries, inaccessible paths and inputs larger than 16 MiB bypass caching. Generator failures still propagate. There is no automatic eviction.
