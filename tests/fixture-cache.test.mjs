import assert from "node:assert/strict";
import { chmod, mkdtemp, readFile, readdir, symlink, truncate, rm, writeFile } from "node:fs/promises";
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
  await chmod(file, 0o400);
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

test("Unsafe or unavailable caches leave unrelated files alone", async (t) => {
  const cache = await setup(t);
  const other = await setup(t);
  const target = join(other, "data");
  await writeFile(target, "private");
  let calls = 0;
  const load = (dir) => syntheticFixture(dir, "input", async () => Buffer.from(String(++calls)));
  await load(cache);
  const file = join(cache, (await readdir(cache))[0]);
  await chmod(file, 0o600);
  await truncate(file, 20 * 1024 * 1024);
  await chmod(file, 0o400);
  assert.equal(String(await load(cache)), "2");
  await rm(file);
  await symlink(target, file);
  assert.equal(String(await load(cache)), "3");
  assert.equal(await readFile(target, "utf8"), "private");
  assert.equal(await readFile(file, "utf8"), "private");
  const link = join(cache, "link");
  await symlink(other, link);
  assert.equal(String(await load(link + "/")), "4");
  assert.equal(String(await load(target)), "5");
  await chmod(other, 0o755);
  assert.equal(String(await load(other)), "6");
  assert.deepEqual(await readdir(other), ["data"]);
});
