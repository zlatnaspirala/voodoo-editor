#include "joltc_bridge.h"

#include <Jolt/Jolt.h>
#include <Jolt/RegisterTypes.h>
#include <Jolt/Core/Factory.h>
#include <Jolt/Core/TempAllocator.h>
#include <Jolt/Core/JobSystemThreadPool.h>
#include <Jolt/Core/JobSystemSingleThreaded.h>
#include <Jolt/Physics/PhysicsSettings.h>
#include <Jolt/Physics/PhysicsSystem.h>
#include <Jolt/Physics/Collision/Shape/BoxShape.h>
#include <Jolt/Physics/Collision/Shape/SphereShape.h>
#include <Jolt/Physics/Collision/Shape/CapsuleShape.h>
#include <Jolt/Physics/Character/CharacterVirtual.h>
#include <Jolt/Physics/Collision/Shape/ConvexHullShape.h>
#include <Jolt/Physics/Collision/Shape/MeshShape.h>
#include <Jolt/Physics/Body/BodyCreationSettings.h>
#include <Jolt/Physics/Body/BodyActivationListener.h>
#include <vector>
#include <algorithm>
#include <mutex>
#include <memory>

#if defined(__ANDROID__)
#include <android/log.h>
#endif

namespace Layers {
    static constexpr JPH::ObjectLayer NON_MOVING = 0;
    static constexpr JPH::ObjectLayer MOVING = 1;
    static constexpr JPH::ObjectLayer NUM_LAYERS = 2;
}

class BPLayerInterfaceImpl final : public JPH::BroadPhaseLayerInterface {
public:
    JPH::uint GetNumBroadPhaseLayers() const override {
        return Layers::NUM_LAYERS;
    }

    JPH::BroadPhaseLayer GetBroadPhaseLayer(JPH::ObjectLayer inLayer) const override {
        return JPH::BroadPhaseLayer(
            static_cast<JPH::BroadPhaseLayer::Type>(inLayer)
        );
    }

#if defined(JPH_EXTERNAL_PROFILE) || defined(JPH_PROFILE_ENABLED)
    // Jolt exposes this optional debugging callback only when profiling is enabled.
    const char *GetBroadPhaseLayerName(JPH::BroadPhaseLayer inLayer) const override {
        (void)inLayer;
        return "BroadPhase";
    }
#endif
};

class ObjVsBPLayerFilterImpl final : public JPH::ObjectVsBroadPhaseLayerFilter {
public:
    bool ShouldCollide(JPH::ObjectLayer inLayer1, JPH::BroadPhaseLayer inLayer2) const override {
        if (inLayer1 == Layers::NON_MOVING) return inLayer2 == JPH::BroadPhaseLayer(Layers::MOVING);
        return true;
    }
};

class ObjLayerPairFilterImpl final : public JPH::ObjectLayerPairFilter {
public:
    bool ShouldCollide(JPH::ObjectLayer inA, JPH::ObjectLayer inB) const override {
        if (inA == Layers::NON_MOVING) return inB == Layers::MOVING;
        return true;
    }
};

class ContactQueueListener final : public JPH::ContactListener {
public:
    std::mutex mtx;
    std::vector<VoodooJoltCollisionEvent> events;

    void OnContactAdded(const JPH::Body& inBody1, const JPH::Body& inBody2, const JPH::ContactManifold&, JPH::ContactSettings& ioSettings) override {
        std::lock_guard<std::mutex> lock(mtx);
        events.push_back({
            inBody1.GetID().GetIndexAndSequenceNumber(),
            inBody2.GetID().GetIndexAndSequenceNumber(),
            ioSettings.mCombinedRestitution
        });
    }
};

struct CharacterContactQueue {
    std::mutex mtx;
    std::vector<uint32_t> body_ids;

    void record(uint32_t body_id) {
        std::lock_guard<std::mutex> lock(mtx);
        if (std::find(body_ids.begin(), body_ids.end(), body_id) == body_ids.end()) {
            body_ids.push_back(body_id);
        }
    }
};

struct VoodooJoltWorld {
    JPH::TempAllocatorImpl temp_alloc{ 10 * 1024 * 1024 };
#ifdef __EMSCRIPTEN__
    JPH::JobSystemSingleThreaded job_system{ JPH::cMaxPhysicsJobs };
#else
    JPH::JobSystemThreadPool job_system{ JPH::cMaxPhysicsJobs, JPH::cMaxPhysicsBarriers, 4 };
#endif
    BPLayerInterfaceImpl bp_interface;
    ObjVsBPLayerFilterImpl obj_vs_bp;
    ObjLayerPairFilterImpl obj_pair;
    ContactQueueListener contact_listener;
    CharacterContactQueue character_contacts;
    JPH::PhysicsSystem physics;
    std::vector<JPH::BodyID> tracked_bodies;
    std::unique_ptr<JPH::CharacterVirtual> fps_character;
};

static inline JPH::EMotionType map_motion(uint8_t mt) {
    return mt == 0 ? JPH::EMotionType::Static
         : (mt == 1 ? JPH::EMotionType::Kinematic : JPH::EMotionType::Dynamic);
}

VoodooJoltWorld* voodoo_jolt_create(float gx, float gy, float gz) {
    // if (!JPH::VerifyJoltVersionID()) {
    //     return nullptr;
    // }
    if (!JPH::VerifyJoltVersionID()) {
#if defined(__ANDROID__)
        __android_log_print(
            ANDROID_LOG_ERROR,
            "VoodooJolt",
            "Jolt version/configuration ID mismatch"
        );
#endif
        return nullptr;
   }

    JPH::RegisterDefaultAllocator();
    if (!JPH::Factory::sInstance) {
        JPH::Factory::sInstance = new JPH::Factory();
    }
    JPH::RegisterTypes();

    auto* w = new VoodooJoltWorld();
    w->physics.Init(4096, 0, 4096, 4096, w->bp_interface, w->obj_vs_bp, w->obj_pair);
    w->physics.SetGravity(JPH::Vec3(gx, gy, gz));
    w->physics.SetContactListener(&w->contact_listener);
    return w;
}

void voodoo_jolt_destroy(VoodooJoltWorld* world) {
    delete world;
}

uint8_t voodoo_jolt_character_create(VoodooJoltWorld* world, float radius, float half_height, float px, float py, float pz) {
    if (!world || radius <= 0.0f || half_height <= 0.0f) return 0;
    JPH::CapsuleShapeSettings capsule_settings(half_height, radius);
    auto shape_result = capsule_settings.Create();
    if (!shape_result.IsValid()) return 0;
    JPH::CharacterVirtualSettings settings;
    settings.mShape = shape_result.Get();
    settings.mShapeOffset = JPH::Vec3(0.0f, half_height + radius, 0.0f);
    settings.mInnerBodyShape = shape_result.Get();
    settings.mInnerBodyLayer = Layers::MOVING;
    settings.mMaxSlopeAngle = JPH::DegreesToRadians(50.0f);
    settings.mCharacterPadding = 0.02f;
    settings.mPredictiveContactDistance = 0.1f;
    settings.mPenetrationRecoverySpeed = 1.0f;
    world->fps_character = std::make_unique<JPH::CharacterVirtual>(
        &settings, JPH::RVec3(px, py, pz), JPH::Quat::sIdentity(), &world->physics);
    return world->fps_character ? 1 : 0;
}

uint8_t voodoo_jolt_character_exists(VoodooJoltWorld* world) {
    return world && world->fps_character ? 1 : 0;
}

void voodoo_jolt_character_destroy(VoodooJoltWorld* world) {
    if (world) world->fps_character.reset();
}

uint8_t voodoo_jolt_character_set_position(VoodooJoltWorld* world, float px, float py, float pz) {
    if (!world || !world->fps_character) return 0;
    auto& character = *world->fps_character;
    character.SetPosition(JPH::RVec3(px, py, pz));
    character.SetLinearVelocity(JPH::Vec3::sZero());
    return 1;
}

uint8_t voodoo_jolt_character_move(VoodooJoltWorld* world, float vx, float vy, float vz, float dt, float* out_position, float* out_velocity, uint8_t* out_grounded) {
    if (!world || !world->fps_character || !out_position || !out_velocity || !out_grounded) return 0;
    auto& character = *world->fps_character;
    character.SetLinearVelocity(JPH::Vec3(vx, vy, vz));
    JPH::CharacterVirtual::ExtendedUpdateSettings update_settings;
    const float safe_dt = std::clamp(dt, 0.0f, 0.1f);
    if (safe_dt > 0.0f) {
        character.ExtendedUpdate(safe_dt, world->physics.GetGravity(), update_settings,
            world->physics.GetDefaultBroadPhaseLayerFilter(Layers::MOVING),
            world->physics.GetDefaultLayerFilter(Layers::MOVING),
            JPH::BodyFilter(), JPH::ShapeFilter(), world->temp_alloc);
        // GetActiveContacts is available across the Jolt versions supported by
        // this bridge and includes the actual body IDs touched by CharacterVirtual.
        for (const auto& contact : character.GetActiveContacts()) {
            if (contact.mHadCollision && !contact.mBodyB.IsInvalid()) {
                world->character_contacts.record(contact.mBodyB.GetIndexAndSequenceNumber());
            }
        }
    }
    const JPH::RVec3 position = character.GetPosition();
    const JPH::Vec3 velocity = character.GetLinearVelocity();
    out_position[0] = static_cast<float>(position.GetX());
    out_position[1] = static_cast<float>(position.GetY());
    out_position[2] = static_cast<float>(position.GetZ());
    out_velocity[0] = velocity.GetX();
    out_velocity[1] = velocity.GetY();
    out_velocity[2] = velocity.GetZ();
    *out_grounded = character.IsSupported() ? 1 : 0;
    return 1;
}

void voodoo_jolt_remove_body(VoodooJoltWorld* world, uint32_t body_id) {
    if (!world || body_id == 0) return;

    JPH::BodyID id(body_id);

    if (id.IsInvalid()) return;

    auto& bi = world->physics.GetBodyInterface();

    if (bi.IsAdded(id)) {
        bi.RemoveBody(id);
        bi.DestroyBody(id);
    }

    world->tracked_bodies.erase(
        std::remove_if(
            world->tracked_bodies.begin(),
            world->tracked_bodies.end(),
            [id](const JPH::BodyID& tracked) {
                return tracked == id;
            }
        ),
        world->tracked_bodies.end()
    );
}

uint32_t voodoo_jolt_add_box(VoodooJoltWorld* world, float hx, float hy, float hz, float px, float py, float pz, float qx, float qy, float qz, float qw, uint8_t motion_type, float mass) {
    auto& bi = world->physics.GetBodyInterface();
    JPH::BoxShapeSettings shape_settings(JPH::Vec3(hx, hy, hz));
    auto shape = shape_settings.Create().Get();
    JPH::ObjectLayer layer = motion_type == 0 ? Layers::NON_MOVING : Layers::MOVING;
    JPH::BodyCreationSettings bcs(shape, JPH::RVec3(px, py, pz), JPH::Quat(qx, qy, qz, qw), map_motion(motion_type), layer);
    bcs.mAllowDynamicOrKinematic = true;
    if (mass > 0.0f) {
        bcs.mOverrideMassProperties = JPH::EOverrideMassProperties::CalculateInertia;
        bcs.mMassPropertiesOverride.mMass = mass;
    }
    JPH::BodyID bid = bi.CreateAndAddBody(bcs, JPH::EActivation::Activate);
    world->tracked_bodies.push_back(bid);
    return bid.GetIndexAndSequenceNumber();
}

uint32_t voodoo_jolt_add_sphere(VoodooJoltWorld* world, float radius, float px, float py, float pz, uint8_t motion_type, float mass) {
    auto& bi = world->physics.GetBodyInterface();
    JPH::SphereShapeSettings shape_settings(radius);
    auto shape = shape_settings.Create().Get();
    JPH::ObjectLayer layer = motion_type == 0 ? Layers::NON_MOVING : Layers::MOVING;
    JPH::BodyCreationSettings bcs(shape, JPH::RVec3(px, py, pz), JPH::Quat::sIdentity(), map_motion(motion_type), layer);
    bcs.mAllowDynamicOrKinematic = true;
    if (mass > 0.0f) {
        bcs.mOverrideMassProperties = JPH::EOverrideMassProperties::CalculateInertia;
        bcs.mMassPropertiesOverride.mMass = mass;
    }
    JPH::BodyID bid = bi.CreateAndAddBody(bcs, JPH::EActivation::Activate);
    world->tracked_bodies.push_back(bid);
    return bid.GetIndexAndSequenceNumber();
}

uint32_t voodoo_jolt_add_convex_hull(
    VoodooJoltWorld* world,
    const float* points_xyz,
    uint32_t point_count,
    float px,
    float py,
    float pz,
    float qx,
    float qy,
    float qz,
    float qw,
    uint8_t motion_type,
    float mass,
    float max_convex_radius
) {
    if (!world || !points_xyz || point_count < 4) return 0;
    auto& bi = world->physics.GetBodyInterface();
    JPH::Array<JPH::Vec3> pts;
    pts.reserve(point_count);
    for (uint32_t i = 0; i < point_count; ++i) {
        pts.push_back(JPH::Vec3(points_xyz[i * 3 + 0], points_xyz[i * 3 + 1], points_xyz[i * 3 + 2]));
    }
    JPH::ConvexHullShapeSettings shape_settings(pts, max_convex_radius > 0.0f ? max_convex_radius : JPH::cDefaultConvexRadius);
    auto result = shape_settings.Create();
    if (!result.IsValid()) return 0;

    JPH::ObjectLayer layer = motion_type == 0 ? Layers::NON_MOVING : Layers::MOVING;
    JPH::BodyCreationSettings bcs(result.Get(), JPH::RVec3(px, py, pz), JPH::Quat(qx, qy, qz, qw), map_motion(motion_type), layer);
    bcs.mAllowDynamicOrKinematic = true;
    if (mass > 0.0f) {
        bcs.mOverrideMassProperties = JPH::EOverrideMassProperties::CalculateInertia;
        bcs.mMassPropertiesOverride.mMass = mass;
    }
    JPH::BodyID bid = bi.CreateAndAddBody(bcs, JPH::EActivation::Activate);
    world->tracked_bodies.push_back(bid);
    return bid.GetIndexAndSequenceNumber();
}

uint32_t voodoo_jolt_add_mesh(
    VoodooJoltWorld* world,
    const float* vertices_xyz,
    uint32_t vertex_count,
    const uint32_t* indices,
    uint32_t index_count,
    float px,
    float py,
    float pz,
    float qx,
    float qy,
    float qz,
    float qw
) {
    if (!world || !vertices_xyz || !indices || vertex_count < 3 || index_count < 3) return 0;
    auto& bi = world->physics.GetBodyInterface();
    JPH::TriangleList tris;
    tris.reserve(index_count / 3);
    for (uint32_t i = 0; i + 2 < index_count; i += 3) {
        uint32_t i0 = indices[i];
        uint32_t i1 = indices[i + 1];
        uint32_t i2 = indices[i + 2];
        if (i0 >= vertex_count || i1 >= vertex_count || i2 >= vertex_count) continue;
        JPH::Float3 v0(vertices_xyz[i0 * 3 + 0], vertices_xyz[i0 * 3 + 1], vertices_xyz[i0 * 3 + 2]);
        JPH::Float3 v1(vertices_xyz[i1 * 3 + 0], vertices_xyz[i1 * 3 + 1], vertices_xyz[i1 * 3 + 2]);
        JPH::Float3 v2(vertices_xyz[i2 * 3 + 0], vertices_xyz[i2 * 3 + 1], vertices_xyz[i2 * 3 + 2]);
        tris.push_back(JPH::Triangle(v0, v1, v2));
    }
    JPH::MeshShapeSettings shape_settings(tris);
    auto result = shape_settings.Create();
    if (!result.IsValid()) return 0;

    JPH::BodyCreationSettings bcs(result.Get(), JPH::RVec3(px, py, pz), JPH::Quat(qx, qy, qz, qw), JPH::EMotionType::Static, Layers::NON_MOVING);
    JPH::BodyID bid = bi.CreateAndAddBody(bcs, JPH::EActivation::DontActivate);
    world->tracked_bodies.push_back(bid);
    return bid.GetIndexAndSequenceNumber();
}

void voodoo_jolt_apply_impulse(VoodooJoltWorld* world, uint32_t body_id, float ix, float iy, float iz) {
    world->physics.GetBodyInterface().AddImpulse(JPH::BodyID(body_id), JPH::Vec3(ix, iy, iz));
}

void voodoo_jolt_set_motion_type(VoodooJoltWorld* world, uint32_t body_id, uint8_t motion_type) {
    if (!world) return;
    auto& bi = world->physics.GetBodyInterface();
    JPH::BodyID bid(body_id);
    JPH::EMotionType mt = map_motion(motion_type);
    JPH::ObjectLayer layer = motion_type == 0 ? Layers::NON_MOVING : Layers::MOVING;
    bi.SetObjectLayer(bid, layer);
    bi.SetMotionType(bid, mt, mt == JPH::EMotionType::Static ? JPH::EActivation::DontActivate : JPH::EActivation::Activate);
    if (mt == JPH::EMotionType::Kinematic) {
        bi.SetLinearAndAngularVelocity(bid, JPH::Vec3::sZero(), JPH::Vec3::sZero());
    }
}

void voodoo_jolt_move_kinematic(
    VoodooJoltWorld* world,
    uint32_t body_id,
    float px,
    float py,
    float pz,
    float qx,
    float qy,
    float qz,
    float qw,
    float dt
) {
    if (!world) return;
    auto& bi = world->physics.GetBodyInterface();
    JPH::BodyID bid(body_id);
    bi.MoveKinematic(
        bid,
        JPH::RVec3(px, py, pz),
        JPH::Quat(qx, qy, qz, qw).Normalized(),
        dt > 1e-5f ? dt : (1.0f / 60.0f)
    );
}

void voodoo_jolt_set_position_and_rotation(
    VoodooJoltWorld* world,
    uint32_t body_id,
    float px,
    float py,
    float pz,
    float qx,
    float qy,
    float qz,
    float qw
) {
    if (!world) return;
    auto& bi = world->physics.GetBodyInterface();
    JPH::BodyID bid(body_id);
    bi.SetPositionAndRotation(
        bid,
        JPH::RVec3(px, py, pz),
        JPH::Quat(qx, qy, qz, qw).Normalized(),
        JPH::EActivation::Activate
    );
    // Static bodies have no velocity; only Dynamic bodies accept velocity resets.
    if (bi.GetMotionType(bid) == JPH::EMotionType::Dynamic) {
        bi.SetLinearVelocity(bid, JPH::Vec3::sZero());
        bi.SetAngularVelocity(bid, JPH::Vec3::sZero());
    }
}

void voodoo_jolt_get_body_velocities(VoodooJoltWorld* world, uint32_t body_id, float* out_linear, float* out_angular) {
    if (!world || !out_linear || !out_angular || body_id == 0) return;
    auto& bi = world->physics.GetBodyInterface();
    const JPH::BodyID id(body_id);
    const JPH::Vec3 linear = bi.GetLinearVelocity(id);
    const JPH::Vec3 angular = bi.GetAngularVelocity(id);
    out_linear[0] = linear.GetX(); out_linear[1] = linear.GetY(); out_linear[2] = linear.GetZ();
    out_angular[0] = angular.GetX(); out_angular[1] = angular.GetY(); out_angular[2] = angular.GetZ();
}

void voodoo_jolt_set_body_velocities(VoodooJoltWorld* world, uint32_t body_id, const float* linear, const float* angular) {
    if (!world || !linear || !angular || body_id == 0) return;
    auto& bi = world->physics.GetBodyInterface();
    const JPH::BodyID id(body_id);
    if (bi.GetMotionType(id) != JPH::EMotionType::Dynamic) return;
    bi.SetLinearAndAngularVelocity(id, JPH::Vec3(linear[0], linear[1], linear[2]), JPH::Vec3(angular[0], angular[1], angular[2]));
}

void voodoo_jolt_step(VoodooJoltWorld* world, float dt) {
    world->physics.Update(dt, 1, &world->temp_alloc, &world->job_system);
}

uint32_t voodoo_jolt_read_transforms(VoodooJoltWorld* world, VoodooJoltBodyTransform* out_buf, uint32_t max_count) {
    auto& bi = world->physics.GetBodyInterface();
    uint32_t n = static_cast<uint32_t>(world->tracked_bodies.size());
    if (n > max_count) n = max_count;
    for (uint32_t i = 0; i < n; ++i) {
        JPH::BodyID bid = world->tracked_bodies[i];
        JPH::RVec3 p;
        JPH::Quat q;
        bi.GetPositionAndRotation(bid, p, q);
        out_buf[i].body_id = bid.GetIndexAndSequenceNumber();
        out_buf[i].pos[0] = static_cast<float>(p.GetX());
        out_buf[i].pos[1] = static_cast<float>(p.GetY());
        out_buf[i].pos[2] = static_cast<float>(p.GetZ());
        out_buf[i].rot[0] = q.GetX();
        out_buf[i].rot[1] = q.GetY();
        out_buf[i].rot[2] = q.GetZ();
        out_buf[i].rot[3] = q.GetW();
    }
    return n;
}

uint32_t voodoo_jolt_poll_character_contacts(VoodooJoltWorld* world, uint32_t* out_buf, uint32_t max_count) {
    if (!world || !out_buf || max_count == 0) return 0;
    std::lock_guard<std::mutex> lock(world->character_contacts.mtx);
    uint32_t count = static_cast<uint32_t>(world->character_contacts.body_ids.size());
    if (count > max_count) count = max_count;
    for (uint32_t i = 0; i < count; ++i) out_buf[i] = world->character_contacts.body_ids[i];
    world->character_contacts.body_ids.erase(
        world->character_contacts.body_ids.begin(),
        world->character_contacts.body_ids.begin() + count
    );
    return count;
}

uint32_t voodoo_jolt_poll_collisions(VoodooJoltWorld* world, VoodooJoltCollisionEvent* out_buf, uint32_t max_count) {
    std::lock_guard<std::mutex> lock(world->contact_listener.mtx);
    uint32_t n = static_cast<uint32_t>(world->contact_listener.events.size());
    if (n > max_count) n = max_count;
    for (uint32_t i = 0; i < n; ++i) {
        out_buf[i] = world->contact_listener.events[i];
    }
    world->contact_listener.events.clear();
    return n;
}
