import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  use: {
    browserName: "chromium",
    headless: true,
    baseURL: "http://127.0.0.1:5173",
  },
  webServer: [
    { stdout: "pipe", stderr: "pipe", command: "cargo run --locked", url: "http://127.0.0.1:3100/api/health", timeout: 180000 },
    { stdout: "pipe", stderr: "pipe", command: "vite apps/web", url: "http://127.0.0.1:5173" },
  ],
});
