import { expect, test } from "@playwright/test";

for (const width of [390, 1440]) {
  test(`keyboard retry reaches the right backend at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");
    await expect(page.getByRole("heading")).toHaveText("__PRODUCT__");
    const button = page.getByRole("button", { name: "Check API" });
    const status = page.getByRole("status");
    await page.keyboard.press("Tab");
    await expect(button).toBeFocused();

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
    outage.resolve();
    await expect(status).toContainText("No response");
    await expect(button).toBeEnabled();
    await expect(button).toBeFocused();
    expect(requests).toBe(1);

    await page.keyboard.press("Enter");
    await expect(status).toHaveText("API available");
    await expect(button).toBeFocused();
    expect(requests).toBe(2);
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
