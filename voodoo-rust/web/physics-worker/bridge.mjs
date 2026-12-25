import { PhysicsWorkerHost } from "./host.mjs";
import { PhysicsWorkerCommand } from "./protocol.mjs";

const MAX_BATCH_COMMANDS = 256;
let host = null;
let state = "idle";
let errorMessage = "";
let latestSnapshot = null;
let latestCharacterState = null;
let pendingSetup = [];
let pendingFrame = null;
let pumping = false;
let diagnosticFrameCount = 0;

function updateRuntimeStatus() {
  const element = globalThis.document?.getElementById("runtime-status");
  if (!element) return;
  if (state === "starting") element.textContent = "VOODOO RUST RUNTIME · STARTING PHYSICS WORKER";
  else if (state === "ready") element.textContent = "VOODOO RUST RUNTIME · PHYSICS WORKER";
  else if (state === "failed") element.textContent = "VOODOO RUST RUNTIME · PHYSICS WORKER FAILED — USING FALLBACK";
}

function fail(error) {
  errorMessage = error instanceof Error ? error.message : String(error);
  state = "failed";
  pendingSetup = [];
  pendingFrame = null;
  updateRuntimeStatus();
  console.error("[RuntimePhysicsWorker]", errorMessage);
}

function enqueueSetup(command, payload = {}) {
  if (state === "failed" || state === "stopped") return false;
  pendingSetup.push({ command, payload });
  pump();
  return true;
}

function mergeFrameCommands(target, incoming) {
  for (const entry of incoming) {
    const key = entry.payload?.entityKey;
    if (entry.command === PhysicsWorkerCommand.SET_KINEMATIC_TARGET && key) {
      const existing = target.commands.findIndex((item) =>
        item.command === entry.command && item.payload?.entityKey === key);
      if (existing >= 0) target.commands[existing] = entry;
      else target.commands.push(entry);
    } else if (entry.command === PhysicsWorkerCommand.CHARACTER_MOVE) {
      const existing = target.commands.findIndex((item) => item.command === entry.command);
      if (existing >= 0) target.commands[existing] = entry;
      else target.commands.push(entry);
    } else {
      target.commands.push(entry);
    }
  }
}

function enqueueFrame(commands, elapsedSeconds) {
  if (state === "failed" || state === "stopped") return false;
  if (!Number.isFinite(elapsedSeconds) || elapsedSeconds < 0) return false;
  if (!pendingFrame) pendingFrame = { commands: [], elapsedSeconds: 0 };
  mergeFrameCommands(pendingFrame, commands);
  pendingFrame.elapsedSeconds = Math.min(0.1, pendingFrame.elapsedSeconds + elapsedSeconds);
  pump();
  return true;
}

async function sendBatches(queue, includeStep = false) {
  while (queue.length && state === "ready") {
    const commands = queue.splice(0, MAX_BATCH_COMMANDS);
    await host.command(PhysicsWorkerCommand.BATCH, { commands });
  }
  if (includeStep && state === "ready") {
    // The frame is sent as one ordered transaction: kinematic targets and
    // character movement are applied before the fixed-step simulation.
    const frame = pendingFrame;
    if (!frame) return;
    pendingFrame = null;
    const remaining = frame.commands.slice();
    for (const entry of remaining) {
      if (entry.payload && (entry.command === PhysicsWorkerCommand.SET_KINEMATIC_TARGET ||
          entry.command === PhysicsWorkerCommand.CHARACTER_MOVE)) {
        entry.payload.elapsedSeconds = frame.elapsedSeconds;
      }
    }
    while (remaining.length > MAX_BATCH_COMMANDS - 1 && state === "ready") {
      const chunk = remaining.splice(0, MAX_BATCH_COMMANDS);
      await host.command(PhysicsWorkerCommand.BATCH, { commands: chunk });
    }
    const commands = remaining;
    commands.push({
      command: PhysicsWorkerCommand.STEP,
      payload: { elapsedSeconds: frame.elapsedSeconds },
    });
    const includesCharacterMove = commands.some((entry) =>
      entry.command === PhysicsWorkerCommand.CHARACTER_MOVE);
    const result = await host.command(PhysicsWorkerCommand.BATCH, { commands });
    let characterResultFound = false;
    for (const item of result?.results ?? []) {
      if (item && Array.isArray(item.position) && Array.isArray(item.velocity) &&
          typeof item.grounded === "boolean") {
        latestCharacterState = item;
        characterResultFound = true;
      }
    }
    if (includesCharacterMove) {
      diagnosticFrameCount++;
      if (diagnosticFrameCount === 1 || diagnosticFrameCount % 60 === 0) {
        console.info("[RuntimePhysicsWorker] bridge_character_batch",
          JSON.stringify({
            frame: diagnosticFrameCount,
            commandCount: commands.length,
            elapsedSeconds: frame.elapsedSeconds,
            resultIsObject: !!result && typeof result === "object",
            resultKeys: result && typeof result === "object" ? Object.keys(result) : [],
            resultCount: Array.isArray(result?.results) ? result.results.length : null,
            characterResultFound,
            character: latestCharacterState,
          }));
      }
    }
  }
}

async function pump() {
  if (pumping || state !== "ready") return;
  pumping = true;
  try {
    while (state === "ready") {
      if (pendingSetup.length) {
        await sendBatches(pendingSetup, false);
        continue;
      }
      if (pendingFrame) {
        await sendBatches([], true);
        continue;
      }
      break;
    }
  } catch (error) {
    fail(error);
    if (host) await host.shutdown().catch(() => {});
    // Host shutdown reports "stopped"; retain the failure state so Rust can
    // switch to the deterministic fallback instead of waiting forever.
    state = "failed";
  } finally {
    pumping = false;
    if (state === "ready" && (pendingSetup.length || pendingFrame)) pump();
  }
}

function start(options = {}) {
  if (host) return state === "starting" || state === "ready";
  state = "starting";
  errorMessage = "";
  latestSnapshot = null;
  latestCharacterState = null;
  host = new PhysicsWorkerHost({
    workerUrl: options.workerUrl || "./physics-worker/worker.mjs",
    startupTimeoutMs: options.startupTimeoutMs || 30000,
    requestTimeoutMs: options.requestTimeoutMs || 30000,
    onSnapshot(snapshot) { latestSnapshot = snapshot; },
    onStateChange(next) {
      state = next;
      updateRuntimeStatus();
      if (next === "ready") pump();
    },
  });
  host.start({ gravity: options.gravity || [0, -9.81, 0] })
    .then(() => pump())
    .catch(fail);
  return true;
}

function enqueue(command, payload = {}) {
  if (!Object.values(PhysicsWorkerCommand).includes(command) ||
      command === PhysicsWorkerCommand.BATCH || command === PhysicsWorkerCommand.STEP) {
    throw new TypeError("Unsupported queued physics worker command.");
  }
  return enqueueSetup(command, payload);
}

function takeState() {
  const value = {
    state,
    error: errorMessage || (state === "failed" ? "Physics worker failed; see browser console for diagnostics." : ""),
    snapshot: latestSnapshot,
    character: latestCharacterState,
  };
  // Character state is a latest-value snapshot, not a one-shot event.
  // Keep it available across polls so the Rust frame loop cannot miss a
  // worker response between asynchronous batch completion and polling.
  latestSnapshot = null;
  // Return the plain object. The Rust Emscripten poll wrapper owns the single
  // JSON.stringify call before crossing the JS/WASM boundary.
  return value;
}

async function shutdown() {
  if (!host) {
    state = "stopped";
    return;
  }
  const current = host;
  host = null;
  pendingSetup = [];
  pendingFrame = null;
  await current.shutdown().catch(() => {});
  state = "stopped";
}

globalThis.VoodooPhysicsWorkerBridge = Object.freeze({
  start,
  enqueue,
  enqueueFrame,
  takeState,
  shutdown,
});

globalThis.addEventListener?.("pagehide", () => {
  void shutdown();
}, { once: true });
