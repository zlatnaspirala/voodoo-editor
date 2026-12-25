/**
 * Versioned message contract shared by the HTML5 main thread and physics worker.
 * This stage defines transport only; it does not load or execute Jolt.
 */
export const PHYSICS_WORKER_PROTOCOL_VERSION = 1;

export const PhysicsWorkerMessage = Object.freeze({
  INIT: "init",
  READY: "ready",
  INIT_FAILED: "init_failed",
  COMMAND: "command",
  COMMAND_RESULT: "command_result",
  SNAPSHOT: "snapshot",
  ERROR: "error",
  SHUTDOWN: "shutdown",
  STOPPED: "stopped",
});

export const PhysicsWorkerCommand = Object.freeze({
  CREATE_BODY: "create_body",
  REPLACE_BODY: "replace_body",
  REMOVE_BODY: "remove_body",
  SET_KINEMATIC_TARGET: "set_kinematic_target",
  APPLY_IMPULSE: "apply_impulse",
  CHARACTER_CREATE: "character_create",
  CHARACTER_DESTROY: "character_destroy",
  CHARACTER_TELEPORT: "character_teleport",
  CHARACTER_MOVE: "character_move",
  STEP: "step",
  BATCH: "batch",
  SET_MOTION_TYPE: "set_motion_type",
});

const MESSAGE_TYPES = new Set(Object.values(PhysicsWorkerMessage));
const COMMAND_TYPES = new Set(Object.values(PhysicsWorkerCommand));

export function createPhysicsWorkerMessage(type, sequence, payload = {}, requestId = null) {
  const message = {
    protocolVersion: PHYSICS_WORKER_PROTOCOL_VERSION,
    type,
    sequence,
    payload,
  };
  if (requestId !== null) message.requestId = requestId;
  return message;
}

export function validatePhysicsWorkerMessage(message) {
  if (!message || typeof message !== "object" || Array.isArray(message)) {
    throw new TypeError("Physics worker message must be an object.");
  }
  if (message.protocolVersion !== PHYSICS_WORKER_PROTOCOL_VERSION) {
    throw new Error(
      `Unsupported physics worker protocol version: ${String(message.protocolVersion)}`,
    );
  }
  if (!MESSAGE_TYPES.has(message.type)) {
    throw new Error(`Unknown physics worker message type: ${String(message.type)}`);
  }
  if (!Number.isSafeInteger(message.sequence) || message.sequence < 0) {
    throw new TypeError("Physics worker sequence must be a non-negative safe integer.");
  }
  if (!message.payload || typeof message.payload !== "object" || Array.isArray(message.payload)) {
    throw new TypeError("Physics worker payload must be an object.");
  }
  if (message.requestId !== undefined &&
      (typeof message.requestId !== "string" || message.requestId.length === 0 ||
       message.requestId.length > 128)) {
    throw new TypeError("Physics worker requestId must be a non-empty string of at most 128 characters.");
  }
  if (message.type === PhysicsWorkerMessage.COMMAND) {
    if (!COMMAND_TYPES.has(message.payload.command)) {
      throw new Error(`Unknown physics worker command: ${String(message.payload.command)}`);
    }
    if (!message.requestId) {
      throw new Error("Physics worker commands require a requestId.");
    }
    const commandPayload = message.payload.payload ?? {};
    if (!commandPayload || typeof commandPayload !== "object" || Array.isArray(commandPayload)) {
      throw new TypeError("Physics worker command payload must be an object.");
    }
    const entityCommands = new Set([
      PhysicsWorkerCommand.CREATE_BODY,
      PhysicsWorkerCommand.REPLACE_BODY,
      PhysicsWorkerCommand.REMOVE_BODY,
      PhysicsWorkerCommand.SET_KINEMATIC_TARGET,
      PhysicsWorkerCommand.APPLY_IMPULSE,
      PhysicsWorkerCommand.SET_MOTION_TYPE,
    ]);
    if (entityCommands.has(message.payload.command)) {
      assertStableEntityKey(commandPayload.entityKey);
    }
    if (message.payload.command === PhysicsWorkerCommand.BATCH) {
      if (!Array.isArray(commandPayload.commands) || commandPayload.commands.length > 256) {
        throw new RangeError("Physics worker batches must contain at most 256 commands.");
      }
      for (const entry of commandPayload.commands) {
        if (!entry || !COMMAND_TYPES.has(entry.command) || entry.command === PhysicsWorkerCommand.BATCH) {
          throw new Error("Physics worker batch contains an unsupported command.");
        }
        if (!entry.payload || typeof entry.payload !== "object" || Array.isArray(entry.payload)) {
          throw new TypeError("Physics worker batch command payload must be an object.");
        }
        if (entityCommands.has(entry.command) || entry.command === PhysicsWorkerCommand.SET_MOTION_TYPE) {
          assertStableEntityKey(entry.payload.entityKey);
        }
      }
    }
    if (message.payload.command === PhysicsWorkerCommand.STEP &&
        (!Number.isFinite(commandPayload.elapsedSeconds) ||
         commandPayload.elapsedSeconds < 0 || commandPayload.elapsedSeconds > 0.1)) {
      throw new RangeError("Physics worker step elapsedSeconds must be between 0 and 0.1.");
    }
  }
  return message;
}

export function assertStableEntityKey(entityKey) {
  if (typeof entityKey !== "string" || entityKey.length === 0 || entityKey.length > 128) {
    throw new TypeError("Physics entity keys must be non-empty strings of at most 128 characters.");
  }
  return entityKey;
}
