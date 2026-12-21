import { createHash, randomUUID } from "node:crypto";
import { lstat, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";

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
  const file = join(cache, key);
  await mkdir(cache, { recursive: true, mode: 0o700 });
  try {
    if ((await lstat(file)).isFile()) {
      const entry = await readFile(file);
      const bytes = entry.subarray(32);
      if (checksum(key, bytes).equals(entry.subarray(0, 32))) return Buffer.from(bytes);
    }
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }

  const generated = await generate();
  if (!Buffer.isBuffer(generated)) throw new TypeError("Expected synthetic input bytes");
  const bytes = Buffer.from(generated);
  // Racing writers may repeat generation, but readers only see complete files.
  const temp = join(cache, randomUUID());
  try {
    await writeFile(temp, Buffer.concat([checksum(key, bytes), bytes]), { flag: "wx", mode: 0o400 });
    await rename(temp, file);
  } finally {
    await rm(temp, { force: true });
  }
  return bytes;
}
