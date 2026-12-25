import createJoltPhysicsModule from "./jolt-physics-worker.mjs";
import {
  createPhysicsWorkerMessage,
  PhysicsWorkerCommand,
  PhysicsWorkerMessage,
  validatePhysicsWorkerMessage,
} from "./protocol.mjs";

const FIXED_DT = 1 / 60;
const MAX_SUBSTEPS = 4;
const MAX_BODIES = 4096;
const MAX_COLLISIONS = 4096;
const MAX_CHARACTER_CONTACTS = 256;
const MAX_GEOMETRY_VERTICES = 1_000_000;
const MAX_GEOMETRY_INDICES = 3_000_000;

let moduleInstance = null;
let world = 0;
let sequence = 0;
let accumulator = 0;
let bodyByEntity = new Map();
let entityByBody = new Map();
let messageQueue = Promise.resolve();
let characterMoveDiagnosticCount = 0;

function send(type, payload = {}, requestId = null) {
  self.postMessage(createPhysicsWorkerMessage(type, sequence++, payload, requestId));
}

function finiteNumber(value, name) {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new TypeError(`${name} must be a finite number.`);
  }
  return value;
}

function vector(value, length, name, fallback = null) {
  const source = value ?? fallback;
  if (!Array.isArray(source) || source.length !== length) {
    throw new TypeError(`${name} must contain exactly ${length} numbers.`);
  }
  return source.map((item, index) => finiteNumber(item, `${name}[${index}]`));
}

function requiredBody(entityKey) {
  const bodyId = bodyByEntity.get(entityKey);
  if (bodyId === undefined) throw new Error(`Unknown physics entity key: ${entityKey}`);
  return bodyId;
}

function allocateTyped(values, heapName, bytesPerElement) {
  const byteLength = values.length * bytesPerElement;
  const pointer = moduleInstance._malloc(byteLength);
  if (!pointer) throw new Error("Jolt WASM memory allocation failed.");
  const heap = moduleInstance[heapName];
  if (bytesPerElement === 4) heap.set(values, pointer >>> 2);
  return { pointer, byteLength };
}

function withFloatArray(values, callback) {
  const allocation = allocateTyped(values, "HEAPF32", 4);
  try { return callback(allocation.pointer); }
  finally { moduleInstance._free(allocation.pointer); }
}

function withGeometry(points, callback) {
  if (!Array.isArray(points) || points.length < 4 || points.length > MAX_GEOMETRY_VERTICES) {
    throw new RangeError(`Geometry must contain between 4 and ${MAX_GEOMETRY_VERTICES} vertices.`);
  }
  const flat = points.flatMap((point, index) => vector(point, 3, `points[${index}]`));
  return withFloatArray(flat, callback);
}

function createBody(payload) {
  if (bodyByEntity.size >= MAX_BODIES) throw new RangeError("Physics worker body limit reached.");
  const entityKey = payload.entityKey;
  if (typeof entityKey !== "string" || !entityKey || entityKey.length > 128) {
    throw new TypeError("create_body requires a stable entityKey.");
  }
  if (bodyByEntity.has(entityKey)) throw new Error(`Physics body already exists: ${entityKey}`);

  const shape = payload.shape;
  if (!shape || typeof shape !== "object") throw new TypeError("create_body requires shape data.");
  const transform = payload.transform ?? {};
  const position = vector(transform.position, 3, "transform.position", [0, 0, 0]);
  const rotation = vector(transform.rotation, 4, "transform.rotation", [0, 0, 0, 1]);
  const motionType = payload.motionType ?? 2;
  if (![0, 1, 2].includes(motionType)) throw new RangeError("motionType must be 0 (static), 1 (kinematic), or 2 (dynamic).");
  const mass = finiteNumber(payload.mass ?? 1, "mass");
  if (mass < 0) throw new RangeError("mass cannot be negative.");

  let bodyId = 0;
  switch (shape.type) {
    case "box": {
      const half = vector(shape.halfExtents, 3, "shape.halfExtents");
      if (half.some((value) => value <= 0)) throw new RangeError("Box half extents must be positive.");
      bodyId = moduleInstance._voodoo_jolt_add_box(
        world, ...half, ...position, ...rotation, motionType, mass,
      );
      break;
    }
    case "sphere": {
      const radius = finiteNumber(shape.radius, "shape.radius");
      if (radius <= 0) throw new RangeError("Sphere radius must be positive.");
      bodyId = moduleInstance._voodoo_jolt_add_sphere(
        world, radius, ...position, motionType, mass,
      );
      break;
    }
    case "convex_hull": {
      const points = shape.points;
      bodyId = withGeometry(points, (pointer) => moduleInstance._voodoo_jolt_add_convex_hull(
        world, pointer, points.length, ...position, ...rotation, motionType, mass,
        finiteNumber(shape.maxConvexRadius ?? 0, "shape.maxConvexRadius"),
      ));
      break;
    }
    case "triangle_mesh": {
      const vertices = shape.vertices;
      const indices = shape.indices;
      if (!Array.isArray(vertices) || vertices.length < 3 || vertices.length > MAX_GEOMETRY_VERTICES) {
        throw new RangeError("Triangle mesh vertex count is invalid.");
      }
      if (!Array.isArray(indices) || indices.length < 3 || indices.length > MAX_GEOMETRY_INDICES || indices.length % 3 !== 0) {
        throw new RangeError("Triangle mesh indices must contain complete triangles within the configured limit.");
      }
      const flatVertices = vertices.flatMap((point, index) => vector(point, 3, `vertices[${index}]`));
      const checkedIndices = indices.map((index, i) => {
        if (!Number.isSafeInteger(index) || index < 0 || index >= vertices.length) {
          throw new RangeError(`indices[${i}] is outside the vertex array.`);
        }
        return index;
      });
      const vertexAllocation = allocateTyped(flatVertices, "HEAPF32", 4);
      const indexAllocation = moduleInstance._malloc(checkedIndices.length * 4);
      if (!indexAllocation) {
        moduleInstance._free(vertexAllocation.pointer);
        throw new Error("Jolt WASM index allocation failed.");
      }
      moduleInstance.HEAPU32.set(checkedIndices, indexAllocation >>> 2);
      try {
        bodyId = moduleInstance._voodoo_jolt_add_mesh(
          world, vertexAllocation.pointer, vertices.length,
          indexAllocation, checkedIndices.length, ...position, ...rotation,
        );
      } finally {
        moduleInstance._free(indexAllocation);
        moduleInstance._free(vertexAllocation.pointer);
      }
      break;
    }
    default:
      throw new Error(`Unsupported Jolt worker shape: ${String(shape.type)}`);
  }

  if (!bodyId || bodyId === 0xffffffff) throw new Error(`Jolt failed to create body '${entityKey}'.`);
  bodyByEntity.set(entityKey, bodyId);
  entityByBody.set(bodyId, entityKey);
  return { entityKey, created: true };
}

function readSnapshot() {
  const bodyCount = bodyByEntity.size;
  const transforms = [];
  const collisions = [];

  if (bodyCount > 0) {
    const pointer = moduleInstance._malloc(bodyCount * 32);
    if (!pointer) throw new Error("Jolt transform buffer allocation failed.");
    try {
      const count = moduleInstance._voodoo_jolt_read_transforms(world, pointer, bodyCount);
      const view = new DataView(moduleInstance.HEAPU8.buffer);
      for (let i = 0; i < count; i++) {
        const offset = pointer + i * 32;
        const bodyId = view.getUint32(offset, true);
        const entityKey = entityByBody.get(bodyId);
        if (!entityKey) continue;
        transforms.push({
          entityKey,
          position: [
            view.getFloat32(offset + 4, true),
            view.getFloat32(offset + 8, true),
            view.getFloat32(offset + 12, true),
          ],
          rotation: [
            view.getFloat32(offset + 16, true),
            view.getFloat32(offset + 20, true),
            view.getFloat32(offset + 24, true),
            view.getFloat32(offset + 28, true),
          ],
        });
      }
    } finally {
      moduleInstance._free(pointer);
    }
  }

  const collisionPointer = moduleInstance._malloc(MAX_COLLISIONS * 12);
  if (!collisionPointer) throw new Error("Jolt collision buffer allocation failed.");
  try {
    const count = moduleInstance._voodoo_jolt_poll_collisions(world, collisionPointer, MAX_COLLISIONS);
    const view = new DataView(moduleInstance.HEAPU8.buffer);
    for (let i = 0; i < count; i++) {
      const offset = collisionPointer + i * 12;
      const entityA = entityByBody.get(view.getUint32(offset, true));
      const entityB = entityByBody.get(view.getUint32(offset + 4, true));
      if (!entityA || !entityB) continue;
      collisions.push({ entityA, entityB, impulse: view.getFloat32(offset + 8, true) });
    }
  } finally {
    moduleInstance._free(collisionPointer);
  }
  const characterContactPointer = moduleInstance._malloc(MAX_CHARACTER_CONTACTS * 4);
  if (!characterContactPointer) throw new Error("Jolt character contact buffer allocation failed.");
  const characterContacts = [];
  try {
    const count = moduleInstance._voodoo_jolt_poll_character_contacts(
      world, characterContactPointer, MAX_CHARACTER_CONTACTS,
    );
    const view = new DataView(moduleInstance.HEAPU8.buffer);
    for (let i = 0; i < count; i++) {
      const entityKey = entityByBody.get(view.getUint32(characterContactPointer + i * 4, true));
      if (entityKey && !characterContacts.includes(entityKey)) characterContacts.push(entityKey);
    }
  } finally {
    moduleInstance._free(characterContactPointer);
  }
  return { transforms, collisions, characterContacts };
}

function commandResult(requestId, result) {
  send(PhysicsWorkerMessage.COMMAND_RESULT, { ok: true, result }, requestId);
}

function executeCommand(command, payload) {
  switch (command) {
    case PhysicsWorkerCommand.CREATE_BODY:
      return createBody(payload);
    case PhysicsWorkerCommand.REPLACE_BODY: {
      const bodyId = requiredBody(payload.entityKey);
      let linear = [0, 0, 0];
      let angular = [0, 0, 0];
      let linearPtr = 0;
      let angularPtr = 0;
      try {
        if (payload.motionType === 2) {
          linearPtr = moduleInstance._malloc(12);
          angularPtr = moduleInstance._malloc(12);
          if (!linearPtr || !angularPtr) throw new Error("Could not allocate worker velocity buffers.");
          moduleInstance._voodoo_jolt_get_body_velocities(world, bodyId, linearPtr, angularPtr);
          linear = Array.from(moduleInstance.HEAPF32.subarray(linearPtr >> 2, (linearPtr >> 2) + 3));
          angular = Array.from(moduleInstance.HEAPF32.subarray(angularPtr >> 2, (angularPtr >> 2) + 3));
        }
      } finally {
        if (linearPtr) moduleInstance._free(linearPtr);
        if (angularPtr) moduleInstance._free(angularPtr);
      }
      executeCommand(PhysicsWorkerCommand.REMOVE_BODY, { entityKey: payload.entityKey });
      const created = executeCommand(PhysicsWorkerCommand.CREATE_BODY, payload);
      if (payload.motionType === 2) {
        linearPtr = moduleInstance._malloc(12);
        angularPtr = moduleInstance._malloc(12);
        if (!linearPtr || !angularPtr) {
          if (linearPtr) moduleInstance._free(linearPtr);
          if (angularPtr) moduleInstance._free(angularPtr);
          throw new Error("Could not allocate replacement velocity buffers.");
        }
        try {
          moduleInstance.HEAPF32.set(linear, linearPtr >> 2);
          moduleInstance.HEAPF32.set(angular, angularPtr >> 2);
          moduleInstance._voodoo_jolt_set_body_velocities(world, requiredBody(payload.entityKey), linearPtr, angularPtr);
        } finally {
          moduleInstance._free(linearPtr);
          moduleInstance._free(angularPtr);
        }
      }
      return { ...created, replaced: true };
    }
    case PhysicsWorkerCommand.REMOVE_BODY: {
      const bodyId = requiredBody(payload.entityKey);
      moduleInstance._voodoo_jolt_remove_body(world, bodyId);
      bodyByEntity.delete(payload.entityKey);
      entityByBody.delete(bodyId);
      return { entityKey: payload.entityKey, removed: true };
    }
    case PhysicsWorkerCommand.SET_KINEMATIC_TARGET: {
      const bodyId = requiredBody(payload.entityKey);
      const position = vector(payload.position, 3, "position");
      const rotation = vector(payload.rotation, 4, "rotation", [0, 0, 0, 1]);
      const dt = finiteNumber(payload.elapsedSeconds ?? FIXED_DT, "elapsedSeconds");
      if (dt < 0 || dt > 0.1) throw new RangeError("elapsedSeconds must be between 0 and 0.1.");
      moduleInstance._voodoo_jolt_move_kinematic(world, bodyId, ...position, ...rotation, dt);
      return { entityKey: payload.entityKey, updated: true };
    }
    case PhysicsWorkerCommand.APPLY_IMPULSE: {
      const bodyId = requiredBody(payload.entityKey);
      const impulse = vector(payload.impulse, 3, "impulse");
      moduleInstance._voodoo_jolt_apply_impulse(world, bodyId, ...impulse);
      return { entityKey: payload.entityKey, applied: true };
    }
    case PhysicsWorkerCommand.SET_MOTION_TYPE: {
      const bodyId = requiredBody(payload.entityKey);
      const motionType = payload.motionType;
      if (![0, 1, 2].includes(motionType)) throw new RangeError("motionType must be 0, 1, or 2.");
      moduleInstance._voodoo_jolt_set_motion_type(world, bodyId, motionType);
      return { entityKey: payload.entityKey, motionType, updated: true };
    }
    case PhysicsWorkerCommand.BATCH: {
      if (!Array.isArray(payload.commands) || payload.commands.length > 256) {
        throw new RangeError("Physics worker batch must contain at most 256 commands.");
      }
      const results = [];
      for (const entry of payload.commands) {
        if (!entry || !entry.command || entry.command === PhysicsWorkerCommand.BATCH) {
          throw new TypeError("Invalid nested physics worker batch command.");
        }
        results.push(executeCommand(entry.command, entry.payload ?? {}));
      }
      return { results };
    }
    case PhysicsWorkerCommand.CHARACTER_CREATE: {
      const position = vector(payload.position, 3, "position", [0, 0, 0]);
      const radius = finiteNumber(payload.radius ?? 0.35, "radius");
      const halfHeight = finiteNumber(payload.halfHeight ?? 0.9, "halfHeight");
      const created = moduleInstance._voodoo_jolt_character_create(world, radius, halfHeight, ...position) !== 0;
      if (!created) throw new Error("Jolt character controller creation failed.");
      console.info("[RuntimePhysicsWorker] character_controller_created",
        JSON.stringify({ position, radius, halfHeight }));
      return { created: true, position };
    }
    case PhysicsWorkerCommand.CHARACTER_DESTROY:
      moduleInstance._voodoo_jolt_character_destroy(world);
      return { destroyed: true };
    case PhysicsWorkerCommand.CHARACTER_TELEPORT: {
      const position = vector(payload.position, 3, "position");
      const moved = moduleInstance._voodoo_jolt_character_set_position(world, ...position) !== 0;
      if (!moved) throw new Error("No Jolt character controller exists to teleport.");
      return { position, teleported: true };
    }
    case PhysicsWorkerCommand.CHARACTER_MOVE: {
      const velocity = vector(payload.velocity, 3, "velocity");
      const dt = finiteNumber(payload.elapsedSeconds, "elapsedSeconds");
      if (dt < 0 || dt > 0.1) throw new RangeError("elapsedSeconds must be between 0 and 0.1.");
      characterMoveDiagnosticCount++;
      const logCharacterMove = characterMoveDiagnosticCount === 1 || characterMoveDiagnosticCount % 60 === 0;
      if (logCharacterMove) {
        console.info("[RuntimePhysicsWorker] character_move_received",
          JSON.stringify({ count: characterMoveDiagnosticCount, velocity, elapsedSeconds: dt }));
      }
      const positionPointer = moduleInstance._malloc(12);
      const velocityPointer = moduleInstance._malloc(12);
      const groundedPointer = moduleInstance._malloc(1);
      if (!positionPointer || !velocityPointer || !groundedPointer) {
        if (positionPointer) moduleInstance._free(positionPointer);
        if (velocityPointer) moduleInstance._free(velocityPointer);
        if (groundedPointer) moduleInstance._free(groundedPointer);
        throw new Error("Jolt character output allocation failed.");
      }
      try {
        const ok = moduleInstance._voodoo_jolt_character_move(
          world, ...velocity, dt, positionPointer, velocityPointer, groundedPointer,
        );
        if (!ok) throw new Error("No Jolt character controller exists to move.");
        const position = Array.from(moduleInstance.HEAPF32.subarray(positionPointer >>> 2, (positionPointer >>> 2) + 3));
        const resolvedVelocity = Array.from(moduleInstance.HEAPF32.subarray(velocityPointer >>> 2, (velocityPointer >>> 2) + 3));
        const grounded = moduleInstance.HEAPU8[groundedPointer] !== 0;
        if (logCharacterMove) {
          console.info("[RuntimePhysicsWorker] character_move_result",
            JSON.stringify({ count: characterMoveDiagnosticCount, position, velocity: resolvedVelocity, grounded }));
        }
        return { position, velocity: resolvedVelocity, grounded };
      } finally {
        moduleInstance._free(positionPointer);
        moduleInstance._free(velocityPointer);
        moduleInstance._free(groundedPointer);
      }
    }
    case PhysicsWorkerCommand.STEP: {
      const elapsed = finiteNumber(payload.elapsedSeconds, "elapsedSeconds");
      if (elapsed < 0 || elapsed > 0.1) throw new RangeError("step elapsedSeconds must be between 0 and 0.1.");
      accumulator = Math.min(accumulator + elapsed, FIXED_DT * MAX_SUBSTEPS);
      let steps = 0;
      while (accumulator + 1e-6 >= FIXED_DT && steps < MAX_SUBSTEPS) {
        moduleInstance._voodoo_jolt_step(world, FIXED_DT);
        accumulator -= FIXED_DT;
        steps++;
      }
      const snapshot = readSnapshot();
      send(PhysicsWorkerMessage.SNAPSHOT, { ...snapshot, substeps: steps });
      return { substeps: steps };
    }
    default:
      throw new Error(`Unsupported physics worker command: ${String(command)}`);
  }
}

async function initialize(payload) {
  const gravity = vector(payload.gravity, 3, "gravity", [0, -9.81, 0]);
  const wasmUrl = new URL("./jolt-physics-worker.wasm", import.meta.url).href;
  moduleInstance = await createJoltPhysicsModule({
    locateFile: (path) => path.endsWith(".wasm") ? wasmUrl : new URL(path, import.meta.url).href,
  });
  for (const heapName of ["HEAPF32", "HEAPU32", "HEAPU8"]) {
    const heap = moduleInstance[heapName];
    if (!heap || typeof heap.set !== "function" || !heap.buffer) {
      throw new Error(`Jolt WASM runtime is missing exported ${heapName}; rebuild the physics worker with the required Emscripten heap exports.`);
    }
  }
  world = moduleInstance._voodoo_jolt_create(...gravity);
  if (!world) throw new Error("Jolt could not create its worker-owned physics world.");
  accumulator = 0;
  bodyByEntity = new Map();
  entityByBody = new Map();
  send(PhysicsWorkerMessage.READY, {
    backend: "jolt-wasm-worker",
    protocolVersion: 1,
    fixedTimestep: FIXED_DT,
    maxSubsteps: MAX_SUBSTEPS,
  });
}

async function handleMessage(event) {
  let message;
  try {
    message = validatePhysicsWorkerMessage(event.data);
    if (message.type === PhysicsWorkerMessage.INIT) {
      if (world) throw new Error("Jolt physics worker is already initialized.");
      await initialize(message.payload);
      return;
    }
    if (message.type === PhysicsWorkerMessage.SHUTDOWN) {
      if (world) moduleInstance._voodoo_jolt_destroy(world);
      world = 0;
      moduleInstance = null;
      bodyByEntity.clear();
      entityByBody.clear();
      send(PhysicsWorkerMessage.STOPPED, {});
      return;
    }
    if (message.type !== PhysicsWorkerMessage.COMMAND) {
      throw new Error(`Unexpected message type for physics worker: ${message.type}`);
    }
    if (!world || !moduleInstance) throw new Error("Jolt physics worker is not initialized.");
    try {
      const result = executeCommand(message.payload.command, message.payload.payload ?? {});
      commandResult(message.requestId, result);
    } catch (error) {
      send(PhysicsWorkerMessage.COMMAND_RESULT, {
        ok: false,
        error: error instanceof Error ? error.message : String(error),
      }, message.requestId);
    }
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    if (event.data?.type === PhysicsWorkerMessage.INIT) {
      send(PhysicsWorkerMessage.INIT_FAILED, { message: detail });
    } else {
      send(PhysicsWorkerMessage.ERROR, { message: detail });
    }
  }
}

self.addEventListener("message", (event) => {
  // Serialize async initialization and shutdown so a Stop request cannot race
  // the WASM module load and accidentally leave a late-created Jolt world alive.
  messageQueue = messageQueue.then(() => handleMessage(event));
});
