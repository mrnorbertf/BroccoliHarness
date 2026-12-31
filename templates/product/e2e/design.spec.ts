import { expect, test, type Locator } from "@playwright/test";
import { captureStep } from "./evidence";

async function resolvedBackground(element: Locator, token: "--card" | "--primary") {
  return element.evaluate((anchor, variable) => {
    const probe = document.createElement("span");
    probe.hidden = true;
    probe.style.backgroundColor = `var(${variable})`;
    anchor.append(probe);
    const background = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return background;
  }, token);
}

test("[skill-design-delivery] Design module", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Check API" })).toBeVisible();
  await page.getByRole("link", { name: "Design system" }).press("Enter");
  const title = page.getByRole("heading", { name: "The last train" });
  const preview = page.getByRole("article", { name: "The last train" });
  const action = page.getByRole("button", { name: "Add scene" });
  const paper = page.getByRole("button", { name: "Paper" });
  const dusk = page.getByRole("button", { name: "Dusk" });
  await expect(paper).toHaveAttribute("aria-pressed", "true");
  await expect(dusk).toHaveAttribute("aria-pressed", "false");
  await expect(title).toBeVisible();
  await expect(preview).toHaveCSS("background-color", await resolvedBackground(preview, "--card"));
  await expect(action).toHaveCSS("background-color", await resolvedBackground(action, "--primary"));

  await dusk.press("Enter");
  await expect(paper).toHaveAttribute("aria-pressed", "false");
  await expect(dusk).toHaveAttribute("aria-pressed", "true");
  await expect(preview).toHaveCSS("background-color", await resolvedBackground(preview, "--card"));
  await expect(action).toHaveCSS("background-color", await resolvedBackground(action, "--primary"));
  await expect(title).toBeVisible();
  await expect(page.getByText("A letter on the platform")).toBeVisible();
  await captureStep(page, "design-module-dusk", "Switch from Paper to Dusk",
    "The page template and its action adopt the theme while keeping their content.",
    "The same populated project uses Dusk background and action tokens.");
});

test("[skill-design-delivery] Design catalog", async ({ page }) => {
  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`/?catalog&viewport=${width}#workspace`);
    const field = page.getByRole("textbox", { name: "Scene title" });
    const submit = page.getByRole("button", { name: "Add scene" });
    await expect(page.getByRole("button", { name: "Saving…" })).toBeDisabled();
    await expect(page.getByRole("textbox", { name: "Project name" })).toHaveAttribute("aria-invalid", "true");
    await field.focus();
    await page.keyboard.press("Tab");
    await expect(submit).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(field).toBeFocused();
    await expect(field).toHaveAccessibleDescription("Name the next scene in the outline. Enter a scene title.");
    await captureStep(page, `design-catalog-${width}-error`, "Submit the empty title by keyboard",
      "The labelled title field regains focus and describes the error.",
      "Enter a scene title is visible and associated with the focused field.");

    const title = "Rooftop at dusk ".trimEnd().padEnd(80, "x");
    await field.fill(title);
    await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    await expect(page.getByRole("status")).toHaveText(`${title} added.`);
    await expect(page.getByText(title, { exact: true })).toBeVisible();
    await expect(field).not.toHaveAttribute("aria-invalid", "true");
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    await captureStep(page, `design-catalog-${width}-success`, "Enter a long title and retry",
      "A single new row and its status appear without horizontal overflow.",
      `The new scene and success message wrap within the available ${width}px.`);
  }
});

test("[skill-design-delivery] Motion storytelling", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/?catalog#workspace");
  const field = page.getByRole("textbox", { name: "Scene title" });
  const replay = page.getByRole("button", { name: "Replay transition" });
  const scene = page.getByText("Rooftop at dusk", { exact: true });
  const arrival = page.locator("[data-arrival]");
  await field.fill("Rooftop at dusk");
  await field.press("Enter");
  await expect(scene).toBeVisible();
  await expect(arrival).toHaveCSS("animation-name", "scene-arrival");
  const row = page.locator(".ds-scene").filter({ hasText: "Rooftop at dusk" });
  await replay.focus();
  const bounds = await row.boundingBox();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(replay).toBeFocused();
  await expect(scene).toHaveCount(1);
  expect(await row.boundingBox()).toEqual(bounds);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.keyboard.press("Enter");
  await expect(arrival).toHaveCSS("animation-name", "none");
  await expect(scene).toBeVisible();
  await expect(page.getByRole("status")).toHaveText("Rooftop at dusk added.");
  await captureStep(page, "motion-storytelling-rest", "Replay with reduced motion",
    "The committed scene remains visible without animation or a duplicate row.",
    "The scene and its status are present. Replay keeps keyboard focus.");
});
