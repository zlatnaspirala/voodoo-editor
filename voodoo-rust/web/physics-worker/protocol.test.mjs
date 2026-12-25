import test from "node:test";
import assert from "node:assert/strict";
import {
  createPhysicsWorkerMessage,
  PhysicsWorkerCommand,
  PhysicsWorkerMessage,
  validatePhysicsWorkerMessage,
} from "./protocol.mjs";
import { PhysicsWorkerHost } from "./host.mjs";

class MockWorker {
  constructor() {
    this.listeners = new Map();
    this.terminated = false;
  }
  addEventListener(type, callback) {
    const list = this.listeners.get(type) ?? [];
    list.push(callback);
    this.listeners.set(type, list);
  }
  removeEventListener(type, callback) {
    this.listeners.set(type, (this.listeners.get(type) ?? []).filter((fn) => fn !== callback));
  }
  dispatch(type, data) {
    for (const callback of this.listeners.get(type) ?? []) callback({ data, message: data?.message });
  }
  postMessage(message) {
    if (message.type === PhysicsWorkerMessage.INIT) {
      queueMicrotask(() => this.dispatch("message", createPhysicsWorkerMessage(
        PhysicsWorkerMessage.READY, 0, { protocolVersion: 1, backend: "mock" },
      )));
    } else if (message.type === PhysicsWorkerMessage.COMMAND) {
      queueMicrotask(() => this.dispatch("message", createPhysicsWorkerMessage(
        PhysicsWorkerMessage.COMMAND_RESULT, message.sequence,
        { ok: true, result: { command: message.payload.command } }, message.requestId,
      )));
    } else if (message.type === PhysicsWorkerMessage.SHUTDOWN) {
      queueMicrotask(() => this.dispatch("message", createPhysicsWorkerMessage(
        PhysicsWorkerMessage.STOPPED, message.sequence, {},
      )));
    }
  }
  terminate() {
    this.terminated = true;
  }
}

test("validates protocol version, envelope and command names", () => {
  const valid = createPhysicsWorkerMessage(
    PhysicsWorkerMessage.COMMAND, 1,
    { command: PhysicsWorkerCommand.STEP, payload: { elapsedSeconds: 1 / 60 } },
    "request-1",
  );
  assert.equal(validatePhysicsWorkerMessage(valid), valid);
  assert.throws(() => validatePhysicsWorkerMessage({ ...valid, protocolVersion: 99 }), /protocol version/);
  assert.throws(() => validatePhysicsWorkerMessage({ ...valid, sequence: -1 }), /sequence/);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...valid, payload: { command: "execute_arbitrary_code" },
  }), /Unknown physics worker command/);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...valid, payload: { command: PhysicsWorkerCommand.REMOVE_BODY, payload: {} },
  }), /entity keys/);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...valid, payload: { command: PhysicsWorkerCommand.STEP, payload: { elapsedSeconds: 0.2 } },
  }), /between 0 and 0.1/);
});

test("validates ordered worker batches and motion changes", () => {
  const batch = createPhysicsWorkerMessage(
    PhysicsWorkerMessage.COMMAND, 4,
    { command: PhysicsWorkerCommand.BATCH, payload: { commands: [
      { command: PhysicsWorkerCommand.SET_MOTION_TYPE, payload: { entityKey: "scene:body:1", motionType: 1 } },
      { command: PhysicsWorkerCommand.STEP, payload: { elapsedSeconds: 1 / 60 } },
    ] } },
    "batch-1",
  );
  assert.equal(validatePhysicsWorkerMessage(batch), batch);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...batch,
    payload: { command: PhysicsWorkerCommand.BATCH, payload: { commands: [
      { command: "execute_arbitrary_code", payload: {} },
    ] } },
  }), /unsupported command/);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...batch,
    payload: { command: PhysicsWorkerCommand.BATCH, payload: { commands: [
      { command: PhysicsWorkerCommand.SET_MOTION_TYPE, payload: { motionType: 2 } },
    ] } },
  }), /entity keys/);
  assert.throws(() => validatePhysicsWorkerMessage({
    ...batch,
    payload: { command: PhysicsWorkerCommand.BATCH, payload: { commands: Array(257).fill({
      command: PhysicsWorkerCommand.STEP, payload: { elapsedSeconds: 1 / 60 },
    }) } },
  }), /at most 256/);
});

test("host starts, sends commands, and shuts down cleanly", async () => {
  let worker;
  const host = new PhysicsWorkerHost({
    workerUrl: "./physics-worker/worker.mjs",
    WorkerCtor: class extends MockWorker {
      constructor(...args) {
        super(...args);
        worker = this;
      }
    },
  });
  const ready = await host.start({ gravity: [0, -9.81, 0] });
  assert.equal(ready.backend, "mock");
  assert.equal(host.state, "ready");
  const result = await host.command(PhysicsWorkerCommand.CREATE_BODY, { entityKey: "scene:body:1" });
  assert.equal(result.command, PhysicsWorkerCommand.CREATE_BODY);
  await host.shutdown();
  assert.equal(host.state, "stopped");
  assert.equal(worker.terminated, true);
});

test("host rejects commands before readiness and validates step bounds", async () => {
  const host = new PhysicsWorkerHost({
    workerUrl: "./worker.mjs",
    WorkerCtor: MockWorker,
  });
  await assert.rejects(host.command(PhysicsWorkerCommand.STEP, {}), /not ready/);
  await assert.rejects(host.step(0.2), /between 0 and 0.1/);
});
