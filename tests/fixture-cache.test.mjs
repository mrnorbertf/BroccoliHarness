import assert from "node:assert/strict";
import { chmod, mkdtemp, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { syntheticFixture } from "../.agents/scripts/fixture-cache.mjs";

async function setup(t) {
  const cache = await mkdtemp(join(tmpdir(), "synthetic-"));
  t.after(() => rm(cache, { recursive: true, force: true }));
  return cache;
}

test("[execution-cost] Reuse immutable synthetic fixture inputs through separate run copies", async (t) => {
  const cache = await setup(t);
  let calls = 0;
  const generate = async () => {
    calls++;
    return Buffer.from("red");
  };
  const load = () => syntheticFixture(cache, "color", generate);
  const first = await load();
  const second = await load();
  first.fill(0);
  assert.equal(second.toString(), "red");
  assert.equal((await load()).toString(), "red");
  assert.equal(calls, 1);
});

test("[execution-cost] Invalidate changed fixture inputs and recover from cache corruption", async (t) => {
  const cache = await setup(t);
  let calls = 0;
  const load = (input) => syntheticFixture(cache, input, async () => {
    calls++;
    return Buffer.from(input);
  });
  await load("red");
  const file = join(cache, (await readdir(cache))[0]);
  await chmod(file, 0o600);
  await writeFile(file, "broken");
  assert.equal((await load("red")).toString(), "red");
  await rm(file);
  await load("red");
  assert.equal((await load("blue")).toString(), "blue");
  assert.equal(calls, 4);
  assert.equal((await syntheticFixture(cache, "blue", async () => Buffer.from("new"))).toString(), "new");
});

test("Concurrent synthetic generators publish complete bytes only", async (t) => {
  const cache = await setup(t);
  const load = () => syntheticFixture(cache, "clip", async () => Buffer.alloc(50000, 7));
  for (const copy of await Promise.all(Array.from({ length: 8 }, load))) {
    assert.deepEqual(copy, Buffer.alloc(50000, 7));
  }
  assert.equal((await readdir(cache)).length, 1);
  await assert.rejects(syntheticFixture(cache, "clip", async () => ({ passed: true })), TypeError);
});
