use crate::protocol::{NetEmitMask, ReplicationPacket, SignalMessage};
use std::collections::HashMap;
#[cfg(not(target_os = "emscripten"))]
use std::{collections::VecDeque, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}}, sync::mpsc, thread};
#[cfg(not(target_os = "emscripten"))]
use futures_util::{SinkExt, StreamExt};
#[cfg(not(target_os = "emscripten"))]
use tokio_tungstenite::{connect_async, tungstenite::{Message, http::Uri}};
#[cfg(not(target_os = "emscripten"))]
use std::net::IpAddr;

#[derive(Debug, Clone)]
pub enum NetworkEvent {
    Connected { peer_id: String },
    PeerJoined { peer_id: String },
    Packet { peer_id: String, packet: ReplicationPacket },
    ObjectOwner { entity_slot: u32, peer_id: String },
    ObjectOwnerReleased { entity_slot: u32, peer_id: String },
    EntitySpawned { request_id: u64, network_entity_id: u64, owner_peer_id: String, prefab_key: String, position: [f32; 3], rotation: [f32; 4], scale: [f32; 3] },
    EntityDespawned { network_entity_id: u64, owner_peer_id: String },
    SpawnRejected { request_id: u64, reason: String },
}
pub trait NetTransport: Send + Sync {
    fn connect(&mut self, signaling_url: &str, room: &str);
    fn send_packet(&mut self, packet: &ReplicationPacket);
    fn poll_packets(&mut self) -> Vec<ReplicationPacket>;
    fn connected_peers(&self) -> usize;
    fn is_connected(&self) -> bool;
}

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn voodoo_rtc_connect(url: *const std::ffi::c_char, room: *const std::ffi::c_char);
    fn voodoo_rtc_disconnect();
    fn voodoo_rtc_broadcast(data: *const u8, len: u32);
    fn voodoo_rtc_send_signal(data: *const u8, len: u32);
    fn voodoo_rtc_poll_packet(out_ptr: *mut u8, max_len: u32) -> i32;
    fn voodoo_rtc_peer_count() -> i32;
    fn voodoo_rtc_is_connected() -> i32;
    fn voodoo_rtc_matchmake(url: *const std::ffi::c_char, queue: *const std::ffi::c_char, region: *const std::ffi::c_char, max_players: u32);
    fn voodoo_emscripten_http_fetch(
        method: *const std::ffi::c_char,
        url: *const std::ffi::c_char,
        body: *const std::ffi::c_char,
        content_type: *const std::ffi::c_char,
        request_id: usize,
        timeout_ms: u32,
    );
}

#[cfg(target_os = "emscripten")]
pub fn emscripten_http_fetch(
    method: &std::ffi::CStr,
    url: &std::ffi::CStr,
    body: &std::ffi::CStr,
    content_type: &std::ffi::CStr,
    request_id: usize,
    timeout_ms: u32,
) {
    // SAFETY: all C strings remain alive for the duration of this call. The
    // Emscripten bridge copies them before starting the asynchronous request.
    unsafe {
        voodoo_emscripten_http_fetch(
            method.as_ptr(),
            url.as_ptr(),
            body.as_ptr(),
            content_type.as_ptr(),
            request_id,
            timeout_ms,
        );
    }
}

#[derive(Debug, Clone)]
pub struct NetObjectTrack {
    pub mask: NetEmitMask,
    pub emit_hz: f32,
    pub accum_dt: f32,
    pub initialized: bool,
    pub last_pos: [f32; 3],
    pub last_rot: [f32; 4],
    pub last_scale: [f32; 3],
    pub last_anim: (u32, f32, f32, f32, f32),
    pub last_sprite: (bool, u32, u32, f32, bool),
    pub last_material: ([f32; 4], f32, f32, [f32; 3]),
}

impl Default for NetObjectTrack {
    fn default() -> Self {
        Self {
            mask: NetEmitMask::NONE,
            emit_hz: 20.0,
            accum_dt: 0.0,
            initialized: false,
            last_pos: [0.0; 3],
            last_rot: [0.0, 0.0, 0.0, 1.0],
            last_scale: [1.0; 3],
            last_anim: (0, 0.0, 0.0, 0.0, 0.0),
            last_sprite: (false, 0, 1, 10.0, false),
            last_material: ([1.0; 4], 0.0, 0.5, [0.0; 3]),
        }
    }
}

pub struct NetworkSession {
    connected: bool,
    room: String,
    signaling_url: String,
    inbox: Vec<NetworkEvent>,
    local_peer_id: Option<String>,
    entity_owners: HashMap<u32, String>,
    requested_ownership: std::collections::HashSet<u32>,
    requested_transfers: std::collections::HashSet<u32>,
    next_spawn_request_id: u64,
    outbox: Vec<ReplicationPacket>,
    #[cfg(target_os = "emscripten")]
    recv_scratch: Vec<u8>,
    #[cfg(not(target_os = "emscripten"))]
    native_outbound: Option<mpsc::SyncSender<String>>,
    #[cfg(not(target_os = "emscripten"))]
    native_shutdown: Arc<AtomicBool>,
    #[cfg(not(target_os = "emscripten"))]
    native_inbox: Arc<Mutex<VecDeque<NetworkEvent>>>,
    #[cfg(not(target_os = "emscripten"))]
    native_connected: Arc<AtomicBool>,
    #[cfg(not(target_os = "emscripten"))]
    native_peers: Arc<AtomicUsize>,
    tracked: HashMap<u32, NetObjectTrack>,
}

impl Default for NetworkSession {
    fn default() -> Self {
        Self::new()
    }
}

fn diff3(a: [f32; 3], b: [f32; 3], eps: f32) -> bool {
    (a[0] - b[0]).abs() > eps || (a[1] - b[1]).abs() > eps || (a[2] - b[2]).abs() > eps
}

fn diff4(a: [f32; 4], b: [f32; 4], eps: f32) -> bool {
    (a[0] - b[0]).abs() > eps
        || (a[1] - b[1]).abs() > eps
        || (a[2] - b[2]).abs() > eps
        || (a[3] - b[3]).abs() > eps
}

/// Browser transport policy: secure remote endpoints are allowed; insecure WebSockets
/// are limited to localhost because browsers enforce mixed-content restrictions.
#[cfg(target_os = "emscripten")]
fn signaling_url_is_allowed(url: &str) -> bool {
    if url.starts_with("wss://") {
        return true;
    }
    ["ws://localhost", "ws://127.0.0.1", "ws://[::1]"].iter().any(|prefix| {
        url.strip_prefix(prefix).is_some_and(|tail| {
            tail.is_empty()
                || matches!(tail.as_bytes().first(), Some(b'/' | b':' | b'?'))
        })
    })
}

/// Allows secure remote connections and unencrypted connections only to local/LAN hosts.
#[cfg(not(target_os = "emscripten"))]
fn signaling_url_is_allowed(url: &str) -> bool {
    if url.contains('#') {
        return false;
    }

    let Ok(uri) = Uri::try_from(url) else {
        return false;
    };
    let Some(scheme) = uri.scheme_str() else {
        return false;
    };
    let Some(authority) = uri.authority() else {
        return false;
    };
    if authority.as_str().contains('@') {
        return false;
    }

    let host = authority.host().trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return false;
    }

    match scheme {
        "wss" => true,
        "ws" => is_local_network_host(host),
        _ => false,
    }
}

#[cfg(not(target_os = "emscripten"))]
fn is_local_network_host(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(ip) => {
                !ip.is_unspecified()
                    && (ip.is_loopback() || ip.is_private() || ip.is_link_local())
            }
            IpAddr::V6(ip) => {
                !ip.is_unspecified()
                    && (ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local())
            }
        };
    }

    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
}

impl NetworkSession {
    pub fn new() -> Self {
        Self {
            connected: false,
            room: "arena-01".into(),
            signaling_url: "ws://127.0.0.1:9090/ws".into(),
            inbox: Vec::new(),
            local_peer_id: None,
            entity_owners: HashMap::new(),
            requested_ownership: std::collections::HashSet::new(),
            requested_transfers: std::collections::HashSet::new(),
            next_spawn_request_id: 1,
            outbox: Vec::new(),
            #[cfg(target_os = "emscripten")]
            recv_scratch: vec![0u8; 4096],
            #[cfg(not(target_os = "emscripten"))]
            native_outbound: None,
            #[cfg(not(target_os = "emscripten"))]
            native_shutdown: Arc::new(AtomicBool::new(false)),
            #[cfg(not(target_os = "emscripten"))]
            native_inbox: Arc::new(Mutex::new(VecDeque::new())),
            #[cfg(not(target_os = "emscripten"))]
            native_connected: Arc::new(AtomicBool::new(false)),
            #[cfg(not(target_os = "emscripten"))]
            native_peers: Arc::new(AtomicUsize::new(0)),
            tracked: HashMap::new(),
        }
    }

    pub fn push_incoming_packet(&mut self, packet: ReplicationPacket) { self.inbox.push(NetworkEvent::Packet { peer_id: String::new(), packet }); }
    pub fn local_peer_id(&self) -> Option<&str> { self.local_peer_id.as_deref() }
    pub fn entity_owner(&self, slot: u32) -> Option<&str> { self.entity_owners.get(&slot).map(String::as_str) }
    pub fn owns_entity(&self, slot: u32) -> bool { self.local_peer_id.as_ref().is_some_and(|peer| self.entity_owners.get(&slot) == Some(peer)) }
    pub fn request_ownership(&mut self, slot: u32) {
        if self.entity_owners.contains_key(&slot) || !self.requested_ownership.insert(slot) { return; }
        log::info!("[RuntimeNet] Requesting ownership: entity_slot={slot}");
        if let Ok(json) = serde_json::to_string(&SignalMessage::ClaimObject { entity_slot: slot }) {
            #[cfg(not(target_os = "emscripten"))]
            if self.native_connected.load(Ordering::Acquire) { if let Some(tx) = &self.native_outbound { let _ = tx.try_send(json); } }
            #[cfg(target_os = "emscripten")]
            unsafe { voodoo_rtc_send_signal(json.as_ptr(), json.len() as u32); }
        }
    }
    /// Request a cooperative authority handoff after the local character contacts a remote-owned body.
    pub fn request_ownership_transfer(&mut self, slot: u32) {
        if !self.is_connected()
            || self.owns_entity(slot)
            || !self.requested_transfers.insert(slot)
        {
            return;
        }
        log::info!("[RuntimeNet] Requesting physics ownership transfer: entity_slot={slot}");
        if let Ok(json) = serde_json::to_string(&SignalMessage::RequestObjectTransfer { entity_slot: slot }) {
            #[cfg(not(target_os = "emscripten"))]
            if let Some(tx) = &self.native_outbound {
                let _ = tx.try_send(json);
            }
            #[cfg(target_os = "emscripten")]
            unsafe { voodoo_rtc_send_signal(json.as_ptr(), json.len() as u32); }
        }
    }

    /// Ask the signaling server to allocate a stable network ID and spawn a prefab
    /// for every peer in the current room. The request ID only correlates the response.
    pub fn request_spawn(
        &mut self,
        prefab_key: &str,
        position: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
    ) -> Option<u64> {
        let key = prefab_key.trim();
        if !self.is_connected()
            || key.is_empty()
            || key.len() > 128
            || !key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            || position.iter().chain(rotation.iter()).chain(scale.iter()).any(|v| !v.is_finite())
            || rotation.iter().map(|v| v * v).sum::<f32>() < 1.0e-8
        {
            return None;
        }
        let request_id = self.next_spawn_request_id;
        self.next_spawn_request_id = self.next_spawn_request_id.checked_add(1)?;
        let message = SignalMessage::SpawnEntity {
            request_id,
            prefab_key: key.to_string(),
            position,
            rotation,
            scale,
        };
        let json = serde_json::to_string(&message).ok()?;
        #[cfg(not(target_os = "emscripten"))]
        {
            let tx = self.native_outbound.as_ref()?;
            tx.try_send(json).ok()?;
        }
        #[cfg(target_os = "emscripten")]
        unsafe {
            voodoo_rtc_send_signal(json.as_ptr(), json.len() as u32);
        }
        Some(request_id)
    }

    pub fn poll_events(&mut self) -> Vec<NetworkEvent> {
        #[cfg(target_os = "emscripten")]
        { loop {
            let n = unsafe { voodoo_rtc_poll_packet(self.recv_scratch.as_mut_ptr(), self.recv_scratch.len() as u32) };
            if n == 0 { break; }
            if n < 0 { let needed = (-n) as usize; if needed > 1024 * 1024 { break; } self.recv_scratch.resize(needed, 0); continue; }
            if let Ok(msg) = serde_json::from_slice::<SignalMessage>(&self.recv_scratch[..n as usize]) { self.handle_signal(msg); }
        }}
        #[cfg(not(target_os = "emscripten"))]
        if let Ok(mut queue) = self.native_inbox.lock() { self.inbox.extend(queue.drain(..)); }
        let events = std::mem::take(&mut self.inbox);
        for event in &events {
            match event {
                NetworkEvent::Connected { peer_id } => self.local_peer_id = Some(peer_id.clone()),
                NetworkEvent::ObjectOwner { entity_slot, peer_id } => { self.entity_owners.insert(*entity_slot, peer_id.clone()); self.requested_ownership.remove(entity_slot); self.requested_transfers.remove(entity_slot); }
                NetworkEvent::ObjectOwnerReleased { entity_slot, peer_id } => { if self.entity_owners.get(entity_slot).is_some_and(|owner| owner == peer_id) { self.entity_owners.remove(entity_slot); } self.requested_ownership.remove(entity_slot); self.requested_transfers.remove(entity_slot); }
                NetworkEvent::PeerJoined { .. }
                | NetworkEvent::Packet { .. }
                | NetworkEvent::EntitySpawned { .. }
                | NetworkEvent::EntityDespawned { .. }
                | NetworkEvent::SpawnRejected { .. } => {}
            }
        }
        if self.local_peer_id.is_some() { let slots: Vec<u32> = self.tracked.keys().copied().collect(); for slot in slots { self.request_ownership(slot); } }
        events
    }
    #[cfg(target_os = "emscripten")]
    fn handle_signal(&mut self, message: SignalMessage) {
        match message {
            SignalMessage::Welcome { peer_id, .. } => self.inbox.push(NetworkEvent::Connected { peer_id }),
            SignalMessage::MatchFound { peer_id, .. } => self.inbox.push(NetworkEvent::Connected { peer_id }),
            SignalMessage::PeerJoined { peer_id } => self.inbox.push(NetworkEvent::PeerJoined { peer_id }),
            SignalMessage::PeerPacket { peer_id, packet } => self.inbox.push(NetworkEvent::Packet { peer_id, packet }),
            SignalMessage::Packet { packet } => self.inbox.push(NetworkEvent::Packet { peer_id: String::new(), packet }),
            SignalMessage::ObjectOwner { entity_slot, peer_id } => self.inbox.push(NetworkEvent::ObjectOwner { entity_slot, peer_id }),
            SignalMessage::ObjectOwnerReleased { entity_slot, peer_id } => self.inbox.push(NetworkEvent::ObjectOwnerReleased { entity_slot, peer_id }),
            SignalMessage::EntitySpawned { request_id, network_entity_id, owner_peer_id, prefab_key, position, rotation, scale } => self.inbox.push(NetworkEvent::EntitySpawned { request_id, network_entity_id, owner_peer_id, prefab_key, position, rotation, scale }),
            SignalMessage::EntityDespawned { network_entity_id, owner_peer_id } => self.inbox.push(NetworkEvent::EntityDespawned { network_entity_id, owner_peer_id }),
            SignalMessage::SpawnRejected { request_id, reason } => self.inbox.push(NetworkEvent::SpawnRejected { request_id, reason }),
            _ => {}
        }
    }

    pub fn drain_outbox(&mut self) -> Vec<ReplicationPacket> {
        std::mem::take(&mut self.outbox)
    }

    pub fn room(&self) -> &str {
        &self.room
    }

    pub fn signaling_url(&self) -> &str {
        &self.signaling_url
    }

    /// Configures full or selective per-channel automatic replication on a scene slot.
    pub fn set_entity_sync(&mut self, slot: u32, mask: NetEmitMask, emit_hz: f32) {
        if !mask.any() {
            self.tracked.remove(&slot);
            return;
        }
        let entry = self.tracked.entry(slot).or_default();
        entry.mask = mask;
        entry.emit_hz = emit_hz.clamp(1.0, 120.0);
        entry.initialized = false;
        if self.is_connected() { self.request_ownership(slot); }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_entity_sync_flags(
        &mut self,
        slot: u32,
        pos: bool,
        rot: bool,
        scale: bool,
        vertex_anim: bool,
        sprite_anim: bool,
        material: bool,
        emit_hz: f32,
    ) {
        self.set_entity_sync(
            slot,
            NetEmitMask::from_flags(pos, rot, scale, vertex_anim, sprite_anim, material),
            emit_hz,
        );
    }

    pub fn set_entity_channel(
        &mut self,
        slot: u32,
        channel: NetEmitMask,
        enabled: bool,
        emit_hz: f32,
    ) {
        let cur = self.entity_sync_mask(slot);
        self.set_entity_sync(slot, cur.with(channel, enabled), emit_hz);
    }

    pub fn entity_sync_mask(&self, slot: u32) -> NetEmitMask {
        self.tracked
            .get(&slot)
            .map(|t| t.mask)
            .unwrap_or(NetEmitMask::NONE)
    }

    /// Returns the configured automatic replication rate, or the default rate for an untracked slot.
    pub fn entity_sync_rate_hz(&self, slot: u32) -> f32 {
        self.tracked.get(&slot).map(|track| track.emit_hz).unwrap_or(20.0)
    }

    pub fn tracked_slots(&self) -> Vec<(u32, NetEmitMask)> {
        self.tracked.iter().map(|(&s, t)| (s, t.mask)).collect()
    }

    /// Re-send a full current state for every locally-owned tracked entity.
    /// Called when a peer joins so late joiners do not wait for the next transform change.
    pub fn force_emit_owned_snapshots(&mut self) {
        for (&slot, track) in &mut self.tracked {
            if self.entity_owners.get(&slot) == self.local_peer_id.as_ref() {
                track.initialized = false;
                track.accum_dt = 0.0;
            }
        }
    }

    /// Emits dirty packets according to the object's `NetEmitMask` and target Hz rate.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_tracked_deltas(
        &mut self,
        slot: u32,
        dt: f32,
        pos: [f32; 3],
        rot: [f32; 4],
        scale: [f32; 3],
        anim: Option<(u32, f32, f32, f32, f32)>,
        sprite: Option<(bool, u32, u32, f32, bool)>,
        material: Option<([f32; 4], f32, f32, [f32; 3])>,
    ) {
        let Some(track) = self.tracked.get_mut(&slot) else {
            return;
        };
        if !track.mask.any() {
            return;
        }
        track.accum_dt += dt;
        let interval = 1.0 / track.emit_hz.max(1.0);
        if track.initialized && track.accum_dt < interval {
            return;
        }
        track.accum_dt = 0.0;

        let first = !track.initialized;
        track.initialized = true;

        let want_pos = track.mask.contains(NetEmitMask::POSITION);
        let want_rot = track.mask.contains(NetEmitMask::ROTATION);
        let pos_changed = first || diff3(pos, track.last_pos, 1e-4);
        let rot_changed = first || diff4(rot, track.last_rot, 1e-4);

        let mut packets = Vec::new();
        if want_pos && want_rot {
            if pos_changed || rot_changed {
                packets.push(ReplicationPacket::TransformSnapshot {
                    entity_slot: slot,
                    pos,
                    rot,
                });
                track.last_pos = pos;
                track.last_rot = rot;
            }
        } else {
            if want_pos && pos_changed {
                packets.push(ReplicationPacket::PositionSync {
                    entity_slot: slot,
                    pos,
                });
                track.last_pos = pos;
            }
            if want_rot && rot_changed {
                packets.push(ReplicationPacket::RotationSync {
                    entity_slot: slot,
                    rot,
                });
                track.last_rot = rot;
            }
        }

        if track.mask.contains(NetEmitMask::SCALE) && (first || diff3(scale, track.last_scale, 1e-4))
        {
            packets.push(ReplicationPacket::ScaleSync {
                entity_slot: slot,
                scale,
            });
            track.last_scale = scale;
        }

        if track.mask.contains(NetEmitMask::VERTEX_ANIM) {
            if let Some(a) = anim {
                if first
                    || a.0 != track.last_anim.0
                    || (a.1 - track.last_anim.1).abs() > 1e-3
                    || (a.2 - track.last_anim.2).abs() > 1e-3
                    || (a.3 - track.last_anim.3).abs() > 1e-3
                    || (a.4 - track.last_anim.4).abs() > 1e-3
                {
                    packets.push(ReplicationPacket::VertexAnimSync {
                        entity_slot: slot,
                        mode: a.0,
                        speed: a.1,
                        amplitude: a.2,
                        frequency: a.3,
                        morph_weight: a.4,
                    });
                    track.last_anim = a;
                }
            }
        }

        if track.mask.contains(NetEmitMask::SPRITE_ANIM) {
            if let Some(s) = sprite {
                if first
                    || s.0 != track.last_sprite.0
                    || s.1 != track.last_sprite.1
                    || s.2 != track.last_sprite.2
                    || (s.3 - track.last_sprite.3).abs() > 1e-3
                    || s.4 != track.last_sprite.4
                {
                    packets.push(ReplicationPacket::SpriteAnimSync {
                        entity_slot: slot,
                        enabled: s.0,
                        start_frame: s.1,
                        frame_count: s.2,
                        fps: s.3,
                        flip_x: s.4,
                    });
                    track.last_sprite = s;
                }
            }
        }

        if track.mask.contains(NetEmitMask::MATERIAL) {
            if let Some(m) = material {
                if first
                    || diff4(m.0, track.last_material.0, 1e-3)
                    || (m.1 - track.last_material.1).abs() > 1e-3
                    || (m.2 - track.last_material.2).abs() > 1e-3
                    || diff3(m.3, track.last_material.3, 1e-3)
                {
                    packets.push(ReplicationPacket::MaterialSync {
                        entity_slot: slot,
                        base_color: m.0,
                        metallic: m.1,
                        roughness: m.2,
                        emissive: m.3,
                    });
                    track.last_material = m;
                }
            }
        }

        for pkt in packets {
            self.send_packet(&pkt);
        }
    }

    pub fn emit_position(&mut self, slot: u32, pos: [f32; 3]) {
        self.send_packet(&ReplicationPacket::PositionSync {
            entity_slot: slot,
            pos,
        });
    }

    pub fn emit_rotation(&mut self, slot: u32, rot: [f32; 4]) {
        self.send_packet(&ReplicationPacket::RotationSync {
            entity_slot: slot,
            rot,
        });
    }

    pub fn emit_scale(&mut self, slot: u32, scale: [f32; 3]) {
        self.send_packet(&ReplicationPacket::ScaleSync {
            entity_slot: slot,
            scale,
        });
    }

    pub fn emit_transform(&mut self, slot: u32, pos: [f32; 3], rot: [f32; 4]) {
        self.send_packet(&ReplicationPacket::TransformSnapshot {
            entity_slot: slot,
            pos,
            rot,
        });
    }

    pub fn emit_vertex_anim(
        &mut self,
        slot: u32,
        mode: u32,
        speed: f32,
        amplitude: f32,
        frequency: f32,
        morph_weight: f32,
    ) {
        self.send_packet(&ReplicationPacket::VertexAnimSync {
            entity_slot: slot,
            mode,
            speed,
            amplitude,
            frequency,
            morph_weight,
        });
    }

    pub fn emit_sprite_anim(
        &mut self,
        slot: u32,
        enabled: bool,
        start_frame: u32,
        frame_count: u32,
        fps: f32,
        flip_x: bool,
    ) {
        self.send_packet(&ReplicationPacket::SpriteAnimSync {
            entity_slot: slot,
            enabled,
            start_frame,
            frame_count,
            fps,
            flip_x,
        });
    }

    pub fn emit_material(
        &mut self,
        slot: u32,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
    ) {
        self.send_packet(&ReplicationPacket::MaterialSync {
            entity_slot: slot,
            base_color,
            metallic,
            roughness,
            emissive,
        });
    }
}


#[cfg(not(target_os = "emscripten"))]
fn spawn_native_socket(
    url: String,
    room: Option<String>,
    matchmaking: Option<(String, String, u16)>,
    inbox: Arc<Mutex<VecDeque<NetworkEvent>>>,
    connected: Arc<AtomicBool>,
    peers: Arc<AtomicUsize>,
    shutdown: Arc<AtomicBool>,
) -> mpsc::SyncSender<String> {
    let (out_tx, out_rx) = mpsc::sync_channel::<String>(1024);
    thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(error) => {
                log::error!("Voodoo network runtime failed: {}", error);
                return;
            }
        };
        let join = if let Some((queue, region, max_players)) = matchmaking {
            crate::protocol::SignalMessage::FindMatch { queue, region, max_players }
        } else {
            crate::protocol::SignalMessage::Join { room: room.unwrap_or_else(|| "arena-01".into()) }
        };
        let Ok(join_json) = serde_json::to_string(&join) else { return; };
        runtime.block_on(async move {
          async fn wait_for_shutdown(shutdown: Arc<AtomicBool>) {
              loop {
                  if shutdown.load(Ordering::Acquire) { return; }
                  tokio::time::sleep(std::time::Duration::from_millis(50)).await;
              }
          }
          let mut retry = std::time::Duration::from_millis(500);
          loop {
            if shutdown.load(Ordering::Acquire) { return; }
            let connect_result = tokio::select! {
                result = connect_async(url.as_str()) => Some(result),
                _ = wait_for_shutdown(Arc::clone(&shutdown)) => None,
            };
            let Some(connect_result) = connect_result else { return; };
            let (socket, _) = match connect_result {
                Ok(result) => { log::info!("Voodoo WebSocket transport connected"); retry = std::time::Duration::from_millis(500); result },
                Err(error) => {
                    log::warn!("Voodoo WebSocket connection failed; retrying: {}", error);
                    tokio::select! {
                        _ = tokio::time::sleep(retry) => {},
                        _ = wait_for_shutdown(Arc::clone(&shutdown)) => return,
                    }
                    retry = (retry * 2).min(std::time::Duration::from_secs(15));
                    continue;
                }
            };
            let (mut writer, mut reader) = socket.split();
            let version = serde_json::to_string(&crate::protocol::SignalMessage::ProtocolVersion { version: crate::protocol::PROTOCOL_VERSION }).unwrap();
            if writer.send(Message::Text(version.into())).await.is_err() { return; }
            if writer.send(Message::Text(join_json.clone().into())).await.is_err() { return; }

            let mut poll = tokio::time::interval(std::time::Duration::from_millis(4));
            loop {
                tokio::select! {
                    incoming = reader.next() => {
                        let Some(Ok(frame)) = incoming else { break; };
                        let text = match frame {
                            Message::Text(text) => text,
                            Message::Ping(payload) => {
                                if writer.send(Message::Pong(payload)).await.is_err() { break; }
                                continue;
                            }
                            Message::Pong(_) | Message::Binary(_) | Message::Frame(_) => continue,
                            Message::Close(_) => break,
                        };
                        let Ok(message) = serde_json::from_str::<crate::protocol::SignalMessage>(&text) else { continue; };
                        match message {
                            crate::protocol::SignalMessage::ProtocolVersion { version } if version != crate::protocol::PROTOCOL_VERSION => {
                                log::error!("Voodoo protocol version mismatch: server {}, client {}", version, crate::protocol::PROTOCOL_VERSION);
                                break;
                            }
                            crate::protocol::SignalMessage::Welcome { peer_id, peers: current } => {
                                log::info!("Joined signaling room as peer={peer_id}; {} peer(s) already present", current.len());
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::Connected { peer_id }); }
                                peers.store(current.len(), Ordering::Relaxed);
                                connected.store(true, Ordering::Release);
                            }
                            crate::protocol::SignalMessage::MatchFound { peer_id, peers: current, .. } => {
                                log::info!("Signaling matchmaking joined as peer={peer_id} with {} peer(s)", current.len());
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::Connected { peer_id }); }
                                peers.store(current.len(), Ordering::Relaxed);
                                connected.store(true, Ordering::Release);
                            }
                            crate::protocol::SignalMessage::PeerJoined { peer_id } => {
                                log::info!("Peer joined the signaling room: {peer_id}");
                                peers.fetch_add(1, Ordering::Relaxed);
                                if let Ok(mut queue) = inbox.lock() {
                                    queue.push_back(NetworkEvent::PeerJoined { peer_id });
                                }
                            }
                            crate::protocol::SignalMessage::PeerLeft { .. } => {
                                log::info!("A peer left the signaling room");
                                let _ = peers.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(n.saturating_sub(1)));
                            }
                            crate::protocol::SignalMessage::Packet { packet } => {
                                if let Ok(mut queue) = inbox.lock() { if queue.len() < 4096 { queue.push_back(NetworkEvent::Packet { peer_id: String::new(), packet }); } }
                            }
                            crate::protocol::SignalMessage::PeerPacket { peer_id, packet } => {
                                if let Ok(mut queue) = inbox.lock() { if queue.len() < 4096 { queue.push_back(NetworkEvent::Packet { peer_id, packet }); } }
                            }
                            crate::protocol::SignalMessage::ObjectOwner { entity_slot, peer_id } => {
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::ObjectOwner { entity_slot, peer_id }); }
                            }
                            crate::protocol::SignalMessage::ObjectOwnerReleased { entity_slot, peer_id } => {
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::ObjectOwnerReleased { entity_slot, peer_id }); }
                            }
                            crate::protocol::SignalMessage::EntitySpawned { request_id, network_entity_id, owner_peer_id, prefab_key, position, rotation, scale } => {
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::EntitySpawned { request_id, network_entity_id, owner_peer_id, prefab_key, position, rotation, scale }); }
                            }
                            crate::protocol::SignalMessage::EntityDespawned { network_entity_id, owner_peer_id } => {
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::EntityDespawned { network_entity_id, owner_peer_id }); }
                            }
                            crate::protocol::SignalMessage::SpawnRejected { request_id, reason } => {
                                if let Ok(mut queue) = inbox.lock() { queue.push_back(NetworkEvent::SpawnRejected { request_id, reason }); }
                            }
                            crate::protocol::SignalMessage::Error { message } => {
                                log::warn!("Voodoo multiplayer server: {}", message);
                            }
                            _ => {}
                        }
                    }
                    _ = wait_for_shutdown(Arc::clone(&shutdown)) => {
                        connected.store(false, Ordering::Release);
                        peers.store(0, Ordering::Relaxed);
                        let _ = writer.close().await;
                        return;
                    }
                    _ = poll.tick() => {
                        loop {
                            let json = match out_rx.try_recv() {
                                Ok(json) => json,
                                Err(mpsc::TryRecvError::Empty) => break,
                                Err(mpsc::TryRecvError::Disconnected) => {
                                    connected.store(false, Ordering::Release);
                                    return;
                                }
                            };
                            if writer.send(Message::Text(json.into())).await.is_err() {
                                connected.store(false, Ordering::Release);
                                break;
                            }
                        }
                    }
                }
            }
            connected.store(false, Ordering::Release);
            peers.store(0, Ordering::Relaxed);
            tokio::select! {
                _ = tokio::time::sleep(retry) => {},
                _ = wait_for_shutdown(Arc::clone(&shutdown)) => return,
            }
            retry = (retry * 2).min(std::time::Duration::from_secs(15));
          }
        });
    });
    out_tx
}

impl NetworkSession {
    /// Connects to the server and asks it to place this client into a compatible room.
    pub fn connect_matchmaking(&mut self, server_url: &str, queue: &str, region: &str, max_players: u16) {
        self.stop_native();
        if !signaling_url_is_allowed(server_url) { log::error!("[RuntimeNet] Signaling URL must use wss:// outside localhost"); return; }
        self.signaling_url = server_url.to_string();
        self.room.clear();
        self.connected = false;
        self.local_peer_id = None;
        self.entity_owners.clear();
        self.requested_ownership.clear();
        self.requested_transfers.clear();
        #[cfg(target_os = "emscripten")]
        if let (Ok(url), Ok(q), Ok(r)) = (
            std::ffi::CString::new(server_url),
            std::ffi::CString::new(queue),
            std::ffi::CString::new(region),
        ) {
            unsafe { voodoo_rtc_matchmake(url.as_ptr(), q.as_ptr(), r.as_ptr(), max_players as u32) };
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            self.native_shutdown.store(false, Ordering::Release);
            self.native_connected.store(false, Ordering::Release);
            self.native_peers.store(0, Ordering::Relaxed);
            self.native_outbound = Some(spawn_native_socket(
                server_url.to_string(), None,
                Some((queue.to_string(), region.to_string(), max_players.max(2))),
                Arc::clone(&self.native_inbox), Arc::clone(&self.native_connected),
                Arc::clone(&self.native_peers), Arc::clone(&self.native_shutdown),
            ));
        }
    }
}

impl NetworkSession {
    fn stop_native(&mut self) {
        #[cfg(not(target_os = "emscripten"))]
        {
            self.native_shutdown.store(true, Ordering::Release);
            self.native_outbound.take();
            self.native_connected.store(false, Ordering::Release);
            self.native_peers.store(0, Ordering::Relaxed);
            // Each socket worker owns its own cancellation token. Never reset a token
            // that an older reconnect loop may still be polling.
            self.native_shutdown = Arc::new(AtomicBool::new(false));
        }
    }

    /// Stops the active transport and prevents the native reconnect loop from restarting.
    pub fn disconnect(&mut self) {
        self.stop_native();
        self.connected = false;
        self.local_peer_id = None;
        self.entity_owners.clear();
        self.requested_ownership.clear();
        self.requested_transfers.clear();
        log::info!("[RuntimeNet] Disconnect requested");
        #[cfg(target_os = "emscripten")]
        unsafe { voodoo_rtc_disconnect(); }
    }
}

impl NetTransport for NetworkSession {
    fn connect(&mut self, signaling_url: &str, room: &str) {
        self.stop_native();
        if !signaling_url_is_allowed(signaling_url) { log::error!("[RuntimeNet] Signaling URL must use wss:// outside localhost"); return; }
        log::info!("[RuntimeNet] Connecting to signaling server {} (room {})", signaling_url, room);
        self.signaling_url = signaling_url.to_string();
        self.room = room.to_string();
        self.connected = false;
        self.local_peer_id = None;
        self.entity_owners.clear();
        self.requested_ownership.clear();
        self.requested_transfers.clear();
        #[cfg(target_os = "emscripten")]
        if let (Ok(u), Ok(r)) = (
            std::ffi::CString::new(signaling_url),
            std::ffi::CString::new(room),
        ) {
            unsafe { voodoo_rtc_connect(u.as_ptr(), r.as_ptr()) };
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            self.native_shutdown.store(false, Ordering::Release);
            self.native_connected.store(false, Ordering::Release);
            self.native_peers.store(0, Ordering::Relaxed);
            self.native_outbound = Some(spawn_native_socket(
                signaling_url.to_string(), Some(room.to_string()), None,
                Arc::clone(&self.native_inbox), Arc::clone(&self.native_connected),
                Arc::clone(&self.native_peers), Arc::clone(&self.native_shutdown),
            ));
        }
    }

    fn send_packet(&mut self, packet: &ReplicationPacket) {
        let slot = match packet {
            ReplicationPacket::TransformSnapshot { entity_slot, .. } | ReplicationPacket::PositionSync { entity_slot, .. } | ReplicationPacket::RotationSync { entity_slot, .. } | ReplicationPacket::ScaleSync { entity_slot, .. } | ReplicationPacket::VertexAnimSync { entity_slot, .. } | ReplicationPacket::SpriteAnimSync { entity_slot, .. } | ReplicationPacket::MaterialSync { entity_slot, .. } | ReplicationPacket::ApplyImpulseRpc { entity_slot, .. } => *entity_slot,
        };
        if !self.owns_entity(slot) { return; }
        #[cfg(target_os = "emscripten")]
        {
            if let Ok(bytes) = serde_json::to_vec(packet) {
                if bytes.len() <= crate::protocol::MAX_PACKET_BYTES {
                    unsafe { voodoo_rtc_broadcast(bytes.as_ptr(), bytes.len() as u32) };
                } else {
                    log::warn!("[RuntimeNet] Dropped oversized browser replication packet: {} bytes", bytes.len());
                }
            }
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            if !self.native_connected.load(Ordering::Acquire) { return; }
            if let (Some(tx), Ok(json)) = (&self.native_outbound, serde_json::to_string(
                &crate::protocol::SignalMessage::Packet { packet: packet.clone() }
            )) {
                if json.len() <= crate::protocol::MAX_PACKET_BYTES { let _ = tx.try_send(json); }
            }
        }
    }

    fn poll_packets(&mut self) -> Vec<ReplicationPacket> { self.poll_events().into_iter().filter_map(|e| match e { NetworkEvent::Packet { packet, .. } => Some(packet), _ => None }).collect() }

    fn connected_peers(&self) -> usize {
        #[cfg(target_os = "emscripten")]
        { unsafe { voodoo_rtc_peer_count().max(0) as usize } }
        #[cfg(not(target_os = "emscripten"))]
        { self.native_peers.load(Ordering::Relaxed) }
    }

    fn is_connected(&self) -> bool {
        #[cfg(target_os = "emscripten")]
        { unsafe { voodoo_rtc_is_connected() != 0 } }
        #[cfg(not(target_os = "emscripten"))]
        { self.native_connected.load(Ordering::Acquire) }
    }
}


#[cfg(all(test, not(target_os = "emscripten")))]
mod transport_url_tests {
    use super::signaling_url_is_allowed;

    #[test]
    fn allows_secure_remote_websocket_urls() {
        assert!(signaling_url_is_allowed("wss://multiplayer.example.com/ws"));
        assert!(signaling_url_is_allowed("wss://multiplayer.example.com:9443/voodoo"));
    }

    #[test]
    fn allows_localhost_and_lan_websocket_urls() {
        for url in [
            "ws://localhost:9090/ws",
            "ws://game.localhost/ws",
            "ws://192.168.1.20:9090/ws",
            "ws://10.0.0.8/ws",
            "ws://172.20.0.5/ws",
            "ws://169.254.10.2/ws",
            "ws://[::1]:9090/ws",
            "ws://[fd00::20]:9090/ws",
            "ws://[fe80::20]:9090/ws",
            "ws://voodoo-server.local:9090/ws",
        ] {
            assert!(signaling_url_is_allowed(url), "expected URL to be allowed: {url}");
        }
    }

    #[test]
    fn rejects_insecure_public_and_invalid_urls() {
        for url in [
            "ws://example.com/ws",
            "ws://8.8.8.8:9090/ws",
            "ws://0.0.0.0:9090/ws",
            "ws://[::]:9090/ws",
            "http://localhost:9090/ws",
            "https://example.com/ws",
            "ftp://example.com/file",
            "not a url",
            "ws:///missing-host",
            "ws://user:password@localhost/ws",
            "wss://example.com/ws#fragment",
        ] {
            assert!(!signaling_url_is_allowed(url), "expected URL to be rejected: {url}");
        }
    }
}
