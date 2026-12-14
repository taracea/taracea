import { defineConfig } from "@playwright/test";

// The preview server is started by the caller (scripts or CI) so the broker root
// is under its control. Set TARACEA_WEB_URL to point somewhere else.
const baseURL = process.env.TARACEA_WEB_URL || "http://127.0.0.1:5180";

// Locally, a system browser avoids downloading one. CI uses the Chrome that the
// runner already ships with (TARACEA_CHANNEL=chrome).
const executablePath = process.env.TARACEA_BROWSER || undefined;
const channel = process.env.TARACEA_CHANNEL || undefined;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  workers: 1,
  timeout: 30_000,
  expect: { timeout: 5_000 },
  reporter: [["list"]],
  use: {
    baseURL,
    headless: true,
    channel,
    launchOptions: executablePath ? { executablePath } : {},
  },
});
