import {
  createPhysicsWorkerMessage,
  PhysicsWorkerCommand,
  PhysicsWorkerMessage,
  validatePhysicsWorkerMessage,
} from "./protocol.mjs";

/**
 * Browser-side lifecycle and request host for a dedicated physics worker.
 * The worker implementation is intentionally not connected to Jolt in Stage 2.
 */
export class PhysicsWorkerHost {
  constructor({
    workerUrl,
    WorkerCtor = globalThis.Worker,
    startupTimeoutMs = 10000,
    requestTimeoutMs = 5000,
    onSnapshot = null,
    onStateChange = null,
  }) {
    if (!workerUrl) throw new TypeError("workerUrl is required.");
    if (typeof WorkerCtor !== "function") {
      throw new Error("Web Workers are not available in this browser.");
    }
    this.workerUrl = workerUrl;
    this.WorkerCtor = WorkerCtor;
    this.startupTimeoutMs = startupTimeoutMs;
    this.requestTimeoutMs = requestTimeoutMs;
    this.onSnapshot = onSnapshot;
    this.onStateChange = onStateChange;
    this.state = "idle";
    this.worker = null;
    this.sequence = 0;
    this.requestSequence = 0;
    this.pending = new Map();
    this.readyPromise = null;
    this.shutdownPromise = null;
    this.lastSnapshotSequence = -1;
  }

  start(initOptions = {}) {
    if (this.state !== "idle") {
      return Promise.reject(new Error(`Cannot start physics worker while state is '${this.state}'.`));
    }
    this.#setState("starting");
    this.readyPromise = new Promise((resolve, reject) => {
      this.readyResolve = resolve;
      this.readyReject = reject;
      const timeout = setTimeout(() => {
        this.#fail(new Error(`Physics worker did not become ready within ${this.startupTimeoutMs} ms.`));
      }, this.startupTimeoutMs);
      this.readyTimeout = timeout;
    });

    try {
      this.worker = new this.WorkerCtor(this.workerUrl, {
        type: "module",
        name: "voodoo-physics",
      });
      this.worker.addEventListener("message", this.handleMessage);
      this.worker.addEventListener("error", this.handleError);
      this.worker.addEventListener("messageerror", this.handleMessageError);
      this.#post(PhysicsWorkerMessage.INIT, initOptions);
    } catch (error) {
      this.#fail(error instanceof Error ? error : new Error(String(error)));
    }
    return this.readyPromise;
  }

  command(command, payload = {}) {
    if (this.state !== "ready") {
      return Promise.reject(new Error(`Physics worker is not ready (state: '${this.state}').`));
    }
    if (!Object.values(PhysicsWorkerCommand).includes(command)) {
      return Promise.reject(new Error(`Unsupported physics worker command: ${String(command)}`));
    }
    const requestId = `physics-${++this.requestSequence}`;
    return new Promise((resolve, reject) => {
      const timeout = setTimeout(() => {
        this.pending.delete(requestId);
        reject(new Error(`Physics worker request timed out: ${command}`));
      }, this.requestTimeoutMs);
      this.pending.set(requestId, { resolve, reject, timeout, command });
      try {
        this.#post(PhysicsWorkerMessage.COMMAND, { command, payload }, requestId);
      } catch (error) {
        clearTimeout(timeout);
        this.pending.delete(requestId);
        reject(error);
      }
    });
  }

  async step(elapsedSeconds) {
    if (!Number.isFinite(elapsedSeconds) || elapsedSeconds < 0 || elapsedSeconds > 0.1) {
      throw new RangeError("Physics step elapsedSeconds must be between 0 and 0.1.");
    }
    return this.command(PhysicsWorkerCommand.STEP, { elapsedSeconds });
  }

  shutdown() {
    if (this.state === "stopped") return Promise.resolve();
    if (this.state === "idle") {
      this.#setState("stopped");
      return Promise.resolve();
    }
    if (this.shutdownPromise) return this.shutdownPromise;
    if (this.state === "failed") {
      this.#terminate();
      this.#setState("stopped");
      return Promise.resolve();
    }
    this.#setState("stopping");
    this.shutdownPromise = new Promise((resolve) => {
      const timeout = setTimeout(() => {
        this.#terminate();
        this.#setState("stopped");
        resolve();
      }, this.requestTimeoutMs);
      this.shutdownResolve = () => {
        clearTimeout(timeout);
        this.#terminate();
        this.#setState("stopped");
        resolve();
      };
      try {
        this.#post(PhysicsWorkerMessage.SHUTDOWN, {});
      } catch {
        this.shutdownResolve();
      }
    });
    return this.shutdownPromise;
  }

  handleMessage = (event) => {
    let message;
    try {
      message = validatePhysicsWorkerMessage(event.data);
    } catch (error) {
      this.#fail(error instanceof Error ? error : new Error(String(error)));
      return;
    }

    if (message.sequence < this.sequence - 1) {
      // Older responses are ignored; command results are still matched by requestId.
      if (message.type === PhysicsWorkerMessage.SNAPSHOT) return;
    }

    switch (message.type) {
      case PhysicsWorkerMessage.READY:
        if (this.state !== "starting") return;
        clearTimeout(this.readyTimeout);
        this.#setState("ready");
        this.readyResolve(message.payload);
        break;
      case PhysicsWorkerMessage.INIT_FAILED:
        this.#fail(new Error(message.payload.message || "Physics worker initialization failed."));
        break;
      case PhysicsWorkerMessage.COMMAND_RESULT: {
        const pending = this.pending.get(message.requestId);
        if (!pending) return;
        clearTimeout(pending.timeout);
        this.pending.delete(message.requestId);
        if (message.payload.ok === false) {
          pending.reject(new Error(message.payload.error || `Physics command failed: ${pending.command}`));
        } else {
          pending.resolve(message.payload.result ?? message.payload);
        }
        break;
      }
      case PhysicsWorkerMessage.SNAPSHOT:
        if (message.sequence <= this.lastSnapshotSequence) return;
        this.lastSnapshotSequence = message.sequence;
        if (typeof this.onSnapshot === "function") this.onSnapshot(message.payload, message.sequence);
        if (message.requestId) {
          const pending = this.pending.get(message.requestId);
          if (pending) {
            clearTimeout(pending.timeout);
            this.pending.delete(message.requestId);
            pending.resolve(message.payload);
          }
        }
        break;
      case PhysicsWorkerMessage.ERROR:
        this.#fail(new Error(message.payload.message || "Physics worker reported an error."));
        break;
      case PhysicsWorkerMessage.STOPPED:
        if (this.shutdownResolve) this.shutdownResolve();
        else {
          this.#terminate();
          this.#setState("stopped");
        }
        break;
      default:
        break;
    }
  };

  handleError = (event) => {
    const detail = event?.message || "Physics worker crashed.";
    this.#fail(new Error(detail));
  };

  handleMessageError = () => {
    this.#fail(new Error("Could not deserialize a message from the physics worker."));
  };

  #post(type, payload, requestId = null) {
    if (!this.worker) throw new Error("Physics worker has not been created.");
    const message = createPhysicsWorkerMessage(type, this.sequence++, payload, requestId);
    this.worker.postMessage(message);
  }

  #fail(error) {
    clearTimeout(this.readyTimeout);
    if (this.state === "failed" || this.state === "stopped") return;
    this.#setState("failed");
    if (this.readyReject) this.readyReject(error);
    for (const [requestId, pending] of this.pending) {
      clearTimeout(pending.timeout);
      pending.reject(error);
      this.pending.delete(requestId);
    }
    this.#terminate();
  }

  #terminate() {
    if (!this.worker) return;
    this.worker.removeEventListener("message", this.handleMessage);
    this.worker.removeEventListener("error", this.handleError);
    this.worker.removeEventListener("messageerror", this.handleMessageError);
    this.worker.terminate();
    this.worker = null;
  }

  #setState(nextState) {
    this.state = nextState;
    if (typeof this.onStateChange === "function") this.onStateChange(nextState);
  }
}
