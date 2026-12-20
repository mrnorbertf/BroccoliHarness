import { expect, test } from "@playwright/test";

test("agent sessions isolate cookies and local storage on the same origin", async ({ browser, page, baseURL }) => {
  const context = await browser.newContext({ baseURL });
  try {
    const other = await context.newPage();
    await Promise.all([page.goto("/"), other.goto("/")]);
    expect(other.url()).toBe(page.url());

    const write = (id: string) => {
      document.cookie = `broccoli_probe=${id}; Path=/`;
      localStorage.setItem("broccoli_probe", id);
    };
    const read = () => ({
      cookie: document.cookie.split("; ").find(item => item.startsWith("broccoli_probe=")) ?? null,
      storage: localStorage.getItem("broccoli_probe"),
    });

    await page.evaluate(write, "one");
    expect(await other.evaluate(read)).toEqual({ cookie: null, storage: null });
    await other.evaluate(write, "two");
    expect(await other.evaluate(read)).toEqual({ cookie: "broccoli_probe=two", storage: "two" });
    expect(await page.evaluate(read)).toEqual({ cookie: "broccoli_probe=one", storage: "one" });
  } finally {
    await context.close();
  }
});
