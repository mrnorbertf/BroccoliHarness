import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { test, type Page } from "@playwright/test";

// Call only after checking a synthetic, shareable screen.
export async function captureStep(page: Page, key: string, action: string, expected: string, observed: string) {
  const dir = process.env.BROCCOLI_EVIDENCE_DIR;
  if (!dir) return;
  if (!/^[a-z0-9-]+$/.test(key)) throw new Error("Use a unique lowercase screenshot slug");
  const { retry } = test.info();
  const base = join(dir, key + "-try-" + (retry + 1));
  const viewport = page.viewportSize();
  const size = viewport ? ` · ${viewport.width} × ${viewport.height}` : "";
  const note = { action: action + size + (retry ? ` · retry ${retry}` : ""), expected, observed };
  const png = await page.screenshot({ animations: "disabled" });
  await writeFile(base + ".png", png, { flag: "wx", mode: 0o600 });
  await writeFile(base + ".json", JSON.stringify(note), { flag: "wx", mode: 0o600 });
}
