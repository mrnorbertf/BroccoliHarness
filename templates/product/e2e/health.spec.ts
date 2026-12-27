import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { captureStep } from "./evidence";

for (const width of [390, 1440]) {
  test(`keyboard retry reaches the right backend at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");
    await expect(page.getByRole("heading")).toHaveText("__PRODUCT__");
    const button = page.getByRole("button", { name: "Check API" });
    const status = page.getByRole("status");
    await page.keyboard.press("Tab");
    await expect(button).toHaveCSS("outline-style", "solid");
    await expect(button).toHaveCSS("outline-width", "2px");
    await expect(button).toBeFocused();

    await expect(status).toHaveText("Ready to check");
    await captureStep(page, `health-${width}-1`, "Tab to Check API",
      "The first Tab reaches the check button.",
      "Check API has keyboard focus. The status reads Ready to check.");

    let requests = 0;
    page.on("request", request => {
      if (request.url().endsWith("/api/health")) requests++;
    });
    const outage = Promise.withResolvers<void>();
    await page.route("**/api/health", async route => {
      await outage.promise;
      await route.abort();
    }, { times: 1 });

    await page.keyboard.press("Enter");
    await expect(status).toHaveText("Checking…");
    await expect(button).toBeDisabled();
    await expect(button).toBeFocused();
    await page.keyboard.press("Enter");
    await captureStep(page, `health-${width}-2`, "Press Enter while the first request is pending",
      "The button prevents a second submission without losing focus.",
      "Checking… is visible. Check API is disabled and focused.");
    outage.resolve();
    await expect(status).toContainText("No response");
    await expect(button).toBeEnabled();
    await expect(button).toBeFocused();
    expect(requests).toBe(1);
    await captureStep(page, `health-${width}-3`, "Simulate a network outage",
      "Show a recoverable error and allow another keyboard attempt.",
      `No response is visible. The button is enabled and focused. Requests so far: ${requests}.`);

    await page.keyboard.press("Enter");
    await expect(status).toHaveText("API available");
    await expect(button).toBeFocused();
    expect(requests).toBe(2);
    await captureStep(page, `health-${width}-4`, "Retry with Enter against the real backend",
      "A single retry reaches the local Axum service.",
      `API available is visible. Focus stayed on Check API. Total requests: ${requests}.`);
  });
}

test("malformed JSON keeps the retry button available", async ({ page }) => {
  await page.goto("/");
  const button = page.getByRole("button", { name: "Check API" });
  await page.route("**/api/health", route =>
    route.fulfill({ contentType: "application/json", body: "{" }), { times: 1 });
  await button.click();
  await expect(page.getByRole("status")).toContainText("No response");
  await expect(button).toBeEnabled();
  await expect(button).toBeFocused();
});

// Keep this smoke independent of the intercepted outage and malformed reply.
// The starter has no persistent records or background jobs. Replace those
// entries with real recovery counters when adding either capability.
test("startup serves the application and its live local backend", async ({ page }) => {
  let errors = 0;
  page.on("pageerror", () => { errors++; });
  page.on("console", message => { if (message.type() === "error") errors++; });
  const start = await page.goto("/");
  await expect(page.getByRole("heading")).toHaveText("__PRODUCT__");
  const reply = page.waitForResponse("**/api/health");
  await page.getByRole("button", { name: "Check API" }).press("Enter");
  const response = await reply;
  const body = await response.json();
  const status = page.getByRole("status");
  await expect(status).toHaveText("API available");
  expect(response.ok()).toBe(true);
  expect(body).toMatchObject({ ok: true, product: "__PRODUCT__" });
  const recovery = body.recovery ?? { failed: 0, data: "not-applicable", background: "not-applicable" };
  const dir = process.env.BROCCOLI_EVIDENCE_DIR;
  if (dir && process.env.BROCCOLI_CANDIDATE) {
    await writeFile(join(dir, "application-proof.v1.json"), JSON.stringify({
      version: 1, revision: process.env.BROCCOLI_CANDIDATE,
      startup: { status: start?.status(), ready: start?.ok() },
      smoke: { action: "Activate Check API by keyboard", observed: await status.innerText(), passed: response.ok() },
      logs: { source: "Browser console and uncaught exceptions", errors },
      recovery,
      integrations: [{ name: "local-api", mode: "real", passed: response.ok(), observed: "Local API returned " + body.product }],
    }), { flag: "wx", mode: 0o600 });
  }
  expect(start?.ok()).toBe(true);
  expect(errors).toBe(0);
  expect(recovery.failed).toBe(0);
});
