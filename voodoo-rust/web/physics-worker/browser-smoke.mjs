import { chromium } from "playwright";

const browser = await chromium.launch({
  headless: true,
  args: ["--no-sandbox", "--disable-dev-shm-usage"],
});
const page = await browser.newPage();
const pageErrors = [];
page.on("pageerror", (error) => pageErrors.push(error.message));
page.on("console", (message) => {
  if (message.type() === "error") pageErrors.push(message.text());
});

try {
  await page.goto("http://127.0.0.1:8765/physics-worker/smoke-test.html", {
    waitUntil: "domcontentloaded",
  });
  await page.locator("#run").click();
  await page.waitForFunction(() => {
    const log = document.querySelector("#log")?.textContent ?? "";
    return log.includes("PASS: runtime bridge shutdown completed") || log.includes("FAIL:");
  }, { timeout: 180000 });

  const log = await page.locator("#log").textContent();
  process.stdout.write(log + "\n");
  if (!log.includes("PASS: runtime bridge shutdown completed") || log.includes("FAIL:")) {
    throw new Error("Physics worker browser smoke test failed.");
  }
  if (pageErrors.length) {
    throw new Error("Browser reported errors: " + pageErrors.join("\n"));
  }
} finally {
  await browser.close();
}
