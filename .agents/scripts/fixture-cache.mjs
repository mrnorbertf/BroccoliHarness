import { createHash, randomUUID } from "node:crypto";
import { lstat, mkdir, open, rename, rm, writeFile } from "node:fs/promises";
import { constants } from "node:fs";
import { join, resolve } from "node:path";

function checksum(key, bytes) {
  return createHash("sha256").update(key).update(bytes).digest();
}

/**
 * Opt in only for deterministic synthetic test input bytes in a private local
 * cache. Include every dependency (tool version, options, helper revisions and
 * source digests) in the recipe string. Never cache project data or verdicts.
 * Write the returned Buffer into each run's own fresh temporary directory.
 */
export async function syntheticFixture(cache, recipe, generate) {
  if (typeof recipe !== "string" || !recipe || typeof generate !== "function") {
    throw new TypeError("Expected a synthetic recipe and generator");
  }
  const key = createHash("sha256")
    .update(JSON.stringify([1, recipe, generate.toString()]))
    .digest("hex");
  async function fresh() {
    const generated = await generate();
    if (!Buffer.isBuffer(generated)) throw new TypeError("Expected synthetic input bytes");
    return Buffer.from(generated);
  }

  const limit = 16 * 1024 * 1024;
  let file;
  if (typeof cache !== "string" || !cache.trim()) return fresh();
  cache = resolve(cache);
  try {
    file = join(cache, key);
    await mkdir(cache, { recursive: true, mode: 0o700 });
    const root = await lstat(cache);
    if (!root.isDirectory() || (root.mode & 0o777) !== 0o700 ||
        root.uid !== process.getuid?.()) return fresh();
    const stat = await lstat(file);
    if (!stat.isFile() || stat.nlink !== 1 || stat.uid !== root.uid ||
        stat.size > limit + 32 || (stat.mode & 0o777) !== 0o400) return fresh();
    const handle = await open(file, constants.O_RDONLY | constants.O_NOFOLLOW);
    try {
      const entry = await handle.readFile();
      const bytes = entry.subarray(32);
      if (checksum(key, bytes).equals(entry.subarray(0, 32))) return Buffer.from(bytes);
    } finally {
      await handle.close();
    }
  } catch (error) {
    if (error.code !== "ENOENT") return fresh();
  }

  const bytes = await fresh();
  if (bytes.length > limit) return bytes;
  // Racing writers may repeat generation, but readers only see complete files.
  const temp = join(cache, randomUUID());
  try {
    await writeFile(temp, Buffer.concat([checksum(key, bytes), bytes]), { flag: "wx", mode: 0o400 });
    await rename(temp, file);
  } catch {
    // Cache availability must never decide whether a test runs.
    await rm(temp, { force: true }).catch(() => {});
  }
  return bytes;
}
