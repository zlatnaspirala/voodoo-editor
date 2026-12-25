import { chromium } from "playwright";

const browser = await chromium.launch({
  headless: true,
  args: ["--no-sandbox", "--disable-dev-shm-usage", "--enable-unsafe-webgpu", "--use-angle=swiftshader", "--use-vulkan=swiftshader", "--enable-features=Vulkan,WebGPUDeveloperFeatures", "--disable-vulkan-surface"],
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
  }, null, { timeout: 180000 });

  const log = await page.locator("#log").textContent();
  process.stdout.write(log + "\n");
  if (!log.includes("PASS: runtime bridge shutdown completed") || log.includes("FAIL:")) {
    throw new Error("Physics worker browser smoke test failed.");
  }
  if (pageErrors.length) {
    throw new Error("Browser reported errors: " + pageErrors.join("\n"));
  }
  // Load the actual Rust Web Runtime package and verify that its Emscripten
  // bridge is driving the worker and consuming physics/collision snapshots.
  const runtimePage = await browser.newPage();
  const runtimeErrors = [];
  runtimePage.on("pageerror", (error) => runtimeErrors.push(error.message));
  await runtimePage.goto("http://127.0.0.1:8765/shell.html", {
    waitUntil: "domcontentloaded",
  });
  await runtimePage.waitForFunction(() => {
    const status = document.getElementById("runtime-status")?.textContent ?? "";
    return status.includes("PHYSICS WORKER") || status.includes("USING FALLBACK");
  }, null, { timeout: 180000 });
  const status = await runtimePage.locator("#runtime-status").textContent();
  if (!status.includes("PHYSICS WORKER") || status.includes("FAILED")) {
    throw new Error("Rust Web Runtime did not start its physics worker: " + status);
  }
  await runtimePage.waitForFunction(() =>
    (globalThis.__voodooWorkerRuntimeSnapshotCount ?? 0) >= 3 &&
    (globalThis.__voodooWorkerRuntimeCharacterSnapshotCount ?? 0) >= 1 &&
    (globalThis.__voodooWorkerRuntimeCollisionSnapshotCount ?? 0) > 0 &&
    (globalThis.__voodooWorkerRuntimeCollisionDispatchCount ?? 0) > 0,
  null, { timeout: 180000 });
  const runtimeStats = await runtimePage.evaluate(() => ({
    snapshots: globalThis.__voodooWorkerRuntimeSnapshotCount ?? 0,
    characterSnapshots: globalThis.__voodooWorkerRuntimeCharacterSnapshotCount ?? 0,
    collisionSnapshots: globalThis.__voodooWorkerRuntimeCollisionSnapshotCount ?? 0,
    collisionDispatches: globalThis.__voodooWorkerRuntimeCollisionDispatchCount ?? 0,
  }));
  process.stdout.write("PASS: packaged Rust runtime worker integration " +
    JSON.stringify(runtimeStats) + "\n");
  if (runtimeErrors.length) {
    throw new Error("Runtime browser errors: " + runtimeErrors.join("\n"));
  }
  await runtimePage.close();
} finally {
  await browser.close();
}
