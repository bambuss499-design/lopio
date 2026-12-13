// Screenshots the Lopio UI through the dev-only mock harness (mock.html).
// Used for the unslop audit. Requires the dev dependencies only.
// Usage: node scripts/screenshot.mjs
import { chromium as pw } from "playwright-core";
import Chromium from "@sparticuz/chromium";
import { spawn } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";

const PORT = 14000 + (Date.now() % 2000);
const BASE = `http://127.0.0.1:${PORT}`;
const OUT = "unslop-snapshots";

// Headless chromium needs nss/nspr (extracted from the bundled al2023 archive)
// and fontconfig (extracted by @sparticuz/chromium into /tmp/fonts).
process.env.LD_LIBRARY_PATH = [
  "/tmp/al2023x/lib",
  process.env.LD_LIBRARY_PATH ?? "",
]
  .filter(Boolean)
  .join(":");
process.env.FONTCONFIG_PATH ??= "/tmp/fonts";

rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });

async function waitForServer(url, timeoutMs = 45000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) return;
    } catch {
      /* not up yet */
    }
    await new Promise((r) => setTimeout(r, 300));
  }
  throw new Error(`dev server did not start: ${url}`);
}

const vite = spawn("npx", ["vite", "--port", String(PORT), "--strictPort"], {
  stdio: ["ignore", "pipe", "pipe"],
  detached: true,
});
vite.stderr.on("data", (d) => process.stderr.write(`[vite] ${d}`));
const stopVite = () => {
  try {
    process.kill(-vite.pid, "SIGTERM");
  } catch {
    /* already gone */
  }
};

const shots = [
  { name: "01-onboarding-apikey", url: "/mock.html?screen=onboarding", steps: [] },
  {
    name: "02-onboarding-model",
    url: "/mock.html?screen=onboarding",
    steps: [
      async (p) => {
        await p.fill("#apikey", "sk-xt-demo-key");
        await p.press("#apikey", "Enter");
        await p.waitForTimeout(1100);
      },
    ],
  },
  {
    name: "03-onboarding-name",
    url: "/mock.html?screen=onboarding",
    steps: [
      async (p) => {
        await p.fill("#apikey", "sk-xt-demo-key");
        await p.press("#apikey", "Enter");
        await p.waitForTimeout(1100);
        await p.locator(".model-row").first().click();
        await p.getByRole("button", { name: "Use this model" }).click();
        await p.waitForTimeout(400);
      },
    ],
  },
  {
    name: "04-onboarding-personality",
    url: "/mock.html?screen=onboarding",
    steps: [
      async (p) => {
        await p.fill("#apikey", "sk-xt-demo-key");
        await p.press("#apikey", "Enter");
        await p.waitForTimeout(1100);
        await p.locator(".model-row").first().click();
        await p.getByRole("button", { name: "Use this model" }).click();
        await p.waitForTimeout(400);
        await p.getByRole("button", { name: "Continue" }).click();
        await p.waitForTimeout(300);
      },
    ],
  },
  {
    name: "05-onboarding-voice",
    url: "/mock.html?screen=onboarding",
    steps: [
      async (p) => {
        await p.fill("#apikey", "sk-xt-demo-key");
        await p.press("#apikey", "Enter");
        await p.waitForTimeout(1100);
        await p.locator(".model-row").first().click();
        await p.getByRole("button", { name: "Use this model" }).click();
        await p.waitForTimeout(400);
        await p.getByRole("button", { name: "Continue" }).click();
        await p.waitForTimeout(300);
        await p.getByRole("button", { name: "Continue" }).click();
        await p.waitForTimeout(700);
      },
    ],
  },
  { name: "06-main-idle", url: "/mock.html?screen=main&scene=idle", steps: [], wait: 500 },
  { name: "07-main-chat", url: "/mock.html?screen=main&scene=chat", steps: [], wait: 900 },
  { name: "08-main-listening", url: "/mock.html?screen=main&scene=listening", steps: [], wait: 700 },
  { name: "09-main-speaking", url: "/mock.html?screen=main&scene=speaking", steps: [], wait: 700 },
  { name: "10-settings-general", url: "/mock.html?screen=settings&tab=general", steps: [], wait: 400 },
  { name: "11-settings-models", url: "/mock.html?screen=settings&tab=models", steps: [], wait: 400 },
  { name: "12-settings-voice", url: "/mock.html?screen=settings&tab=voice", steps: [], wait: 500 },
  { name: "13-settings-permissions", url: "/mock.html?screen=settings&tab=permissions", steps: [], wait: 400 },
  { name: "14-settings-actions", url: "/mock.html?screen=settings&tab=actions", steps: [], wait: 400 },
  { name: "15-overlay", url: "/mock.html?screen=overlay", steps: [], wait: 700, viewport: { width: 400, height: 300 } },
];

let browser;
try {
  await waitForServer(`${BASE}/mock.html`);
  const exe = await Chromium.executablePath();
  browser = await pw.launch({
    executablePath: exe,
    args: Chromium.args,
    headless: true,
  });

  let failed = 0;
  for (const shot of shots) {
    const page = await browser.newPage({
      viewport: shot.viewport ?? { width: 1180, height: 780 },
      deviceScaleFactor: 1,
    });
    try {
      await page.goto(`${BASE}${shot.url}`, { waitUntil: "networkidle" });
      for (const step of shot.steps) await step(page);
      if (shot.wait) await page.waitForTimeout(shot.wait);
      await page.screenshot({
        path: `${OUT}/${shot.name}.png`,
        animations: "disabled",
      });
      console.log(`saved ${OUT}/${shot.name}.png`);
    } catch (e) {
      failed += 1;
      console.error(`FAILED ${shot.name}: ${e.message.split("\n")[0]}`);
      try {
        await page.screenshot({ path: `${OUT}/${shot.name}.FAILED.png` });
      } catch {
        /* ignore */
      }
    } finally {
      await page.close();
    }
  }
  if (failed) console.error(`${failed} shot(s) failed`);
} finally {
  await browser?.close();
  stopVite();
}
console.log("done");
