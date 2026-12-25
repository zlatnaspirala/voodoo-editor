use axum::{
    Router,
    extract::{State, ws::{Message, WebSocket, WebSocketUpgrade}},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use std::{
    collections::{HashMap, VecDeque},
    env,
    io::Write,
    net::SocketAddr,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;
use voodoo_net::SignalMessage;

type PeerTx = mpsc::Sender<Message>;

/// Standalone console logger for the dedicated server. The Editor has its own
/// Output-panel logger; this binary must always report its own lifecycle.
struct ServerLogger;

impl log::Log for ServerLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Debug
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(
            stdout,
            "[{}.{:03}] [{}] [{}] {}",
            elapsed.as_secs(),
            elapsed.subsec_millis(),
            record.level(),
            record.target(),
            record.args()
        );
        let _ = stdout.flush();
    }

    fn flush(&self) {}
}

static SERVER_LOGGER: ServerLogger = ServerLogger;

fn init_logging() {
    if let Err(error) = log::set_logger(&SERVER_LOGGER) {
        eprintln!("Failed to initialize dedicated-server logging: {error}");
        return;
    }
    // Keep useful diagnostics while suppressing TRACE-level protocol noise.
    log::set_max_level(log::LevelFilter::Debug);
    log::info!("Dedicated-server logging initialized (TRACE disabled)");
}

#[derive(Clone)]
struct QueuedPeer {
    peer_id: String,
    tx: PeerTx,
}

#[derive(Default)]
struct SignalingState {
    rooms: HashMap<String, HashMap<String, PeerTx>>,
    peer_rooms: HashMap<String, String>,
    queues: HashMap<String, VecDeque<QueuedPeer>>,
    /// Server-issued ownership for legacy scene slots, scoped to a room.
    object_owners: HashMap<(String, u32), String>,
    /// Spawned entities use server-assigned stable IDs, never local scene slots.
    network_entities: HashMap<(String, u64), NetworkEntityRecord>,
    next_network_entity_id: u64,
}

#[derive(Debug, Clone)]
struct NetworkEntityRecord {
    owner_peer_id: String,
    prefab_key: String,
    position: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
}

#[derive(Debug, Clone)]
struct ServerConfig {
    bind: SocketAddr,
    ws_path: String,
    health_path: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "0.0.0.0:9090".parse().expect("valid default listen address"),
            ws_path: "/ws".to_string(),
            health_path: "/healthz".to_string(),
        }
    }
}

impl ServerConfig {
    fn validate(&self) -> Result<(), String> {
        for (name, path) in [
            ("WebSocket", self.ws_path.as_str()),
            ("health", self.health_path.as_str()),
        ] {
            if !path.starts_with('/')
                || path == "/"
                || path.chars().any(|c| c.is_whitespace() || c == '?' || c == '#')
            {
                return Err(format!(
                    "invalid {name} path '{path}': expected an absolute URL path such as /ws"
                ));
            }
        }
        if self.ws_path == self.health_path {
            return Err("WebSocket and health paths must be different".to_string());
        }
        Ok(())
    }
}

fn parse_arguments(
    mut config: ServerConfig,
    args: impl IntoIterator<Item = String>,
) -> Result<Option<ServerConfig>, String> {
    let mut args = args.into_iter().collect::<Vec<_>>().into_iter();
    while let Some(arg) = args.next() {
        let value = |args: &mut std::vec::IntoIter<String>, option: &str| {
            args.next().ok_or_else(|| format!("{option} requires a value"))
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--bind" | "--listen" => {
                let raw = value(&mut args, &arg)?;
                config.bind = raw
                    .parse()
                    .map_err(|error| format!("invalid listen address '{raw}': {error}"))?;
            }
            "--ws-path" => config.ws_path = value(&mut args, &arg)?,
            "--health-path" => config.health_path = value(&mut args, &arg)?,
            _ => return Err(format!("unknown argument '{arg}' (use --help)")),
        }
    }
    config.validate()?;
    Ok(Some(config))
}

fn load_config() -> Result<Option<ServerConfig>, String> {
    let mut config = ServerConfig::default();

    if let Ok(value) = env::var("VOODOO_SERVER_BIND") {
        config.bind = value
            .parse()
            .map_err(|error| format!("invalid VOODOO_SERVER_BIND '{value}': {error}"))?;
    }
    if let Ok(value) = env::var("VOODOO_SERVER_WS_PATH") {
        config.ws_path = value;
    }
    if let Ok(value) = env::var("VOODOO_SERVER_HEALTH_PATH") {
        config.health_path = value;
    }

    parse_arguments(config, env::args().skip(1))
}

fn print_usage() {
    println!(
        "Voodoo Dedicated Server

USAGE:
    voodoo-signaling [OPTIONS]

OPTIONS:
    --bind <IP:PORT>       Listen address (default: 0.0.0.0:9090)
    --listen <IP:PORT>     Alias for --bind
    --ws-path <PATH>       WebSocket endpoint (default: /ws)
    --health-path <PATH>   Health endpoint (default: /healthz)
    -h, --help             Print this help

ENVIRONMENT:
    VOODOO_SERVER_BIND
    VOODOO_SERVER_WS_PATH
    VOODOO_SERVER_HEALTH_PATH

TLS:
    Terminate TLS in a reverse proxy (for example Caddy or nginx) and
    proxy WebSocket upgrades to this server's local HTTP listener."
    );
}

#[tokio::main]
async fn main() {
    init_logging();
    log::info!("Starting Voodoo Dedicated Server");
    let config = match load_config() {
        Ok(Some(config)) => config,
        Ok(None) => {
            print_usage();
            return;
        }
        Err(error) => {
            eprintln!("Voodoo Dedicated Server configuration error: {error}");
            std::process::exit(2);
        }
    };

    let state = Arc::new(RwLock::new(SignalingState::default()));
    let app = build_app(state, &config);

    let listener = match tokio::net::TcpListener::bind(config.bind).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Failed to bind Voodoo Dedicated Server to {}: {error}", config.bind);
            std::process::exit(1);
        }
    };

    log::info!("Listening on http://{}", config.bind);
    log::info!("WebSocket endpoint: ws://{}{}", config.bind, config.ws_path);
    log::info!("Health endpoint:    http://{}{}", config.bind, config.health_path);
    log::info!("For public WSS, terminate TLS at a reverse proxy and forward WebSocket upgrades here.");

    if let Err(error) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("Voodoo Dedicated Server stopped with an error: {error}");
        std::process::exit(1);
    }
    log::info!("Voodoo Dedicated Server stopped.");
}

async fn shutdown_signal() {
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                eprintln!("Failed to install SIGTERM handler: {error}");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        result = tokio::signal::ctrl_c() => {
            if let Err(error) = result {
                eprintln!("Failed to listen for Ctrl+C: {error}");
            }
        }
        _ = terminate => {}
    }

    log::info!("Shutdown requested; stopping the HTTP server gracefully...");
}

fn build_app(state: Arc<RwLock<SignalingState>>, config: &ServerConfig) -> Router {
    Router::new()
        .route(&config.ws_path, get(ws_handler))
        .route(&config.health_path, get(health_handler))
        .with_state(state)
}

async fn health_handler() -> (StatusCode, &'static str) {
    log::debug!("Health check requested");
    (StatusCode::OK, "ok")
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<RwLock<SignalingState>>>,
) -> impl IntoResponse {
    log::debug!("WebSocket upgrade request accepted by route");
    ws.max_message_size(voodoo_net::protocol::MAX_PACKET_BYTES)
        .on_upgrade(|socket| handle_peer(socket, state))
}

async fn handle_peer(socket: WebSocket, state: Arc<RwLock<SignalingState>>) {
    let peer_id = Uuid::new_v4().to_string();
    log::info!("WebSocket client connected peer={peer_id}");
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::channel::<Message>(256);
    let writer_peer_id = peer_id.clone();
    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if let Err(error) = ws_tx.send(msg).await {
                log::warn!("WebSocket send failed peer={writer_peer_id}: {error}");
                break;
            }
        }
    });

    while let Some(item) = ws_rx.next().await {
        let text = match item {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(frame)) => {
                log::debug!("WebSocket close frame received peer={peer_id} frame={frame:?}");
                break;
            },
            Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_)) => continue,
            Err(error) => {
                log::warn!("WebSocket receive failed peer={peer_id}: {error}");
                break;
            },
        };
        if text.len() > voodoo_net::protocol::MAX_PACKET_BYTES {
            log::warn!("Oversized signaling message rejected peer={peer_id} bytes={}", text.len());
            break;
        }
        let message = match serde_json::from_str::<SignalMessage>(&text) {
            Ok(message) => message,
            Err(error) => {
                log::warn!("Invalid signaling JSON peer={peer_id}: {error}");
                continue;
            }
        };
        match message {
            SignalMessage::ProtocolVersion { version } => {
                if version != voodoo_net::protocol::PROTOCOL_VERSION {
                    log::warn!("Protocol version mismatch peer={peer_id} server={} client={version}", voodoo_net::protocol::PROTOCOL_VERSION);
                    send_signal(&tx, &SignalMessage::Error { message: format!("protocol version mismatch: server {}, client {}", voodoo_net::protocol::PROTOCOL_VERSION, version) });
                    break;
                }
            }
            SignalMessage::Join { room } => {
                join_room(&state, &peer_id, &room, &tx).await;
            }
            SignalMessage::FindMatch { queue, region, max_players } => {
                enqueue_match(&state, &peer_id, &queue, &region, max_players, &tx).await;
            }
            SignalMessage::LeaveQueue => {
                log::debug!("Peer left matchmaking queue peer={peer_id}");
                remove_from_queues(&state, &peer_id).await;
            }
            SignalMessage::SpawnEntity { request_id, prefab_key, position, rotation, scale } => {
                spawn_network_entity(&state, &peer_id, request_id, prefab_key, position, rotation, scale).await;
            }
            SignalMessage::ClaimObject { entity_slot } => { claim_object(&state, &peer_id, entity_slot).await; }
            SignalMessage::RequestObjectTransfer { entity_slot } => { transfer_object(&state, &peer_id, entity_slot).await; }
            SignalMessage::Packet { packet } => { relay_packet(&state, &peer_id, packet).await; }
            SignalMessage::PeerPacket { .. } => {
                // Never accept a client-supplied identity envelope.
                log::warn!("Rejected client-supplied peer identity envelope peer={peer_id}");
            }
            SignalMessage::Offer { to, sdp, .. } => {
                relay_to_peer(&state, &peer_id, &to, SignalMessage::Offer {
                    from: Some(peer_id.clone()), to: to.clone(), sdp,
                }).await;
            }
            SignalMessage::Answer { to, sdp, .. } => {
                relay_to_peer(&state, &peer_id, &to, SignalMessage::Answer {
                    from: Some(peer_id.clone()), to: to.clone(), sdp,
                }).await;
            }
            SignalMessage::IceCandidate { to, candidate, .. } => {
                relay_to_peer(&state, &peer_id, &to, SignalMessage::IceCandidate {
                    from: Some(peer_id.clone()), to: to.clone(), candidate,
                }).await;
            }
            _ => {}
        }
    }

    remove_from_queues(&state, &peer_id).await;
    leave_room(&state, &peer_id).await;
    log::info!("WebSocket client disconnected peer={peer_id}");
    writer.abort();
}

fn send_signal(tx: &PeerTx, message: &SignalMessage) {
    if let Ok(json) = serde_json::to_string(message) {
        let _ = tx.try_send(Message::Text(json.into()));
    }
}

async fn join_room(
    state: &Arc<RwLock<RwLockState>>,
    peer_id: &str,
    room: &str,
    tx: &PeerTx,
) {
    let mut guard = state.write().await;
    if guard.peer_rooms.contains_key(peer_id) { return; }
    guard.queues.retain(|_, waiting| {
        waiting.retain(|peer| peer.peer_id != peer_id);
        !waiting.is_empty()
    });

    // Snapshot room state before taking the mutable entry borrow. Keeping the
    // peer-map borrow alive while reading the other state maps violates Rust's
    // aliasing rules.
    let existing: Vec<String> = guard.rooms
        .get(room)
        .map(|peers| peers.keys().cloned().collect())
        .unwrap_or_default();
    let existing_peer_txs: Vec<PeerTx> = guard.rooms
        .get(room)
        .map(|peers| peers.values().cloned().collect())
        .unwrap_or_default();
    let existing_owners: Vec<(u32, String)> = guard.object_owners.iter()
        .filter_map(|((owner_room, slot), owner)| (owner_room == room).then_some((*slot, owner.clone())))
        .collect();
    let existing_entities: Vec<(u64, NetworkEntityRecord)> = guard.network_entities.iter()
        .filter_map(|((entity_room, network_id), record)| (entity_room == room).then_some((*network_id, record.clone())))
        .collect();

    log::info!(
        "Peer joining room peer={peer_id} room={room} existing_peers={}",
        existing.len()
    );
    for peer_tx in existing_peer_txs {
        send_signal(&peer_tx, &SignalMessage::PeerJoined { peer_id: peer_id.to_string() });
    }
    send_signal(tx, &SignalMessage::Welcome { peer_id: peer_id.to_string(), peers: existing });
    for (entity_slot, owner_peer) in existing_owners {
        send_signal(tx, &SignalMessage::ObjectOwner { entity_slot, peer_id: owner_peer });
    }
    for (network_entity_id, record) in existing_entities {
        send_signal(tx, &SignalMessage::EntitySpawned {
            request_id: 0,
            network_entity_id,
            owner_peer_id: record.owner_peer_id,
            prefab_key: record.prefab_key,
            position: record.position,
            rotation: record.rotation,
            scale: record.scale,
        });
    }

    let peers = guard.rooms.entry(room.to_string()).or_default();
    peers.insert(peer_id.to_string(), tx.clone());
    let room_size = peers.len();
    log::info!("Peer joined room peer={peer_id} room={room} room_size={room_size}");
    guard.peer_rooms.insert(peer_id.to_string(), room.to_string());
}

type RwLockState = SignalingState;

async fn enqueue_match(
    state: &Arc<RwLock<RwLockState>>,
    peer_id: &str,
    queue: &str,
    region: &str,
    max_players: u16,
    tx: &PeerTx,
) {
    let max_players = max_players.clamp(2, 64) as usize;
    let queue_key = format!("{}|{}|{}", queue.trim(), region.trim(), max_players);
    let mut guard = state.write().await;
    if guard.peer_rooms.contains_key(peer_id) { return; }
    for waiting in guard.queues.values_mut() {
        waiting.retain(|peer| peer.peer_id != peer_id);
    }
    let position = {
        let waiting = guard.queues.entry(queue_key.clone()).or_default();
        waiting.push_back(QueuedPeer { peer_id: peer_id.to_string(), tx: tx.clone() });
        waiting.len()
    };
    log::info!(
        "Peer entered matchmaking queue peer={peer_id} queue={queue} region={region} max_players={max_players} position={position}"
    );
    send_signal(tx, &SignalMessage::QueueStatus { position });

    loop {
        let group = {
            let Some(waiting) = guard.queues.get_mut(&queue_key) else { break; };
            if waiting.len() < max_players { break; }
            let mut group = Vec::with_capacity(max_players);
            for _ in 0..max_players {
                if let Some(peer) = waiting.pop_front() { group.push(peer); }
            }
            group
        };
        let room = format!("match-{}", Uuid::new_v4().simple());
        log::info!("Matchmaking created room={room} players={}", group.len());
        let peer_ids: Vec<String> = group.iter().map(|peer| peer.peer_id.clone()).collect();
        let mut room_peers = HashMap::new();
        for peer in &group {
            room_peers.insert(peer.peer_id.clone(), peer.tx.clone());
            guard.peer_rooms.insert(peer.peer_id.clone(), room.clone());
        }
        for peer in &group {
            let others = peer_ids.iter().filter(|id| *id != &peer.peer_id).cloned().collect();
            send_signal(&peer.tx, &SignalMessage::MatchFound { peer_id: peer.peer_id.clone(), room: room.clone(), peers: others });
        }
        guard.rooms.insert(room, room_peers);
    }
    guard.queues.retain(|_, waiting| !waiting.is_empty());
}

async fn remove_from_queues(state: &Arc<RwLock<RwLockState>>, peer_id: &str) {
    let mut guard = state.write().await;
    guard.queues.retain(|_, waiting| {
        waiting.retain(|peer| peer.peer_id != peer_id);
        !waiting.is_empty()
    });
}

async fn leave_room(state: &Arc<RwLock<RwLockState>>, peer_id: &str) {
    let mut guard = state.write().await;
    let Some(room) = guard.peer_rooms.remove(peer_id) else { return; };
    let room_empty = if let Some(peers) = guard.rooms.get_mut(&room) {
        peers.remove(peer_id);
        log::info!("Peer left room peer={peer_id} room={room} remaining_peers={}", peers.len());
        for peer_tx in peers.values() {
            let _ = peer_tx.try_send(Message::Text(
                serde_json::to_string(&SignalMessage::PeerLeft { peer_id: peer_id.to_string() })
                    .unwrap_or_default().into()
            ));
        }
        peers.is_empty()
    } else {
        false
    };
    let released_entities: Vec<u64> = guard.network_entities.iter()
        .filter_map(|((entity_room, network_id), record)| {
            (entity_room == &room && record.owner_peer_id == peer_id).then_some(*network_id)
        })
        .collect();
    for network_entity_id in released_entities {
        guard.network_entities.remove(&(room.clone(), network_entity_id));
        if let Some(peers) = guard.rooms.get(&room) {
            let message = SignalMessage::EntityDespawned {
                network_entity_id,
                owner_peer_id: peer_id.to_string(),
            };
            if let Ok(json) = serde_json::to_string(&message) {
                for tx in peers.values() { let _ = tx.try_send(Message::Text(json.clone().into())); }
            }
        }
        log::info!("Despawned network entity owner={peer_id} room={room} network_entity_id={network_entity_id}");
    }
    let released_slots: Vec<u32> = guard.object_owners
        .iter()
        .filter_map(|((owner_room, slot), owner)| {
            (owner_room == &room && owner == peer_id).then_some(*slot)
        })
        .collect();
    for slot in &released_slots {
        guard.object_owners.remove(&(room.clone(), *slot));
        if let Some(peers) = guard.rooms.get(&room) {
            let message = SignalMessage::ObjectOwnerReleased {
                entity_slot: *slot,
                peer_id: peer_id.to_string(),
            };
            if let Ok(json) = serde_json::to_string(&message) {
                for tx in peers.values() {
                    let _ = tx.try_send(Message::Text(json.clone().into()));
                }
            }
        }
        log::info!("Released network object owner peer={peer_id} room={room} entity_slot={slot}");
    }
    if room_empty { guard.rooms.remove(&room); }
}

async fn spawn_network_entity(
    state: &Arc<RwLock<RwLockState>>,
    requester: &str,
    request_id: u64,
    prefab_key: String,
    position: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
) {
    let mut guard = state.write().await;
    let Some(room) = guard.peer_rooms.get(requester).cloned() else { return; };
    let prefab_key = prefab_key.trim().to_string();
    let valid_key = !prefab_key.is_empty()
        && prefab_key.len() <= 128
        && prefab_key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    let finite_transform = position.iter().chain(rotation.iter()).chain(scale.iter()).all(|v| v.is_finite());
    let valid_rotation = rotation.iter().map(|v| v * v).sum::<f32>() >= 1.0e-8;
    if !valid_key || !finite_transform || !valid_rotation {
        if let Some(tx) = guard.rooms.get(&room).and_then(|peers| peers.get(requester)) {
            send_signal(tx, &SignalMessage::SpawnRejected { request_id, reason: "invalid prefab key or transform".into() });
        }
        return;
    }
    let Some(network_entity_id) = guard.next_network_entity_id.checked_add(1) else {
        if let Some(tx) = guard.rooms.get(&room).and_then(|peers| peers.get(requester)) {
            send_signal(tx, &SignalMessage::SpawnRejected { request_id, reason: "network entity ID space exhausted".into() });
        }
        return;
    };
    guard.next_network_entity_id = network_entity_id;
    guard.network_entities.insert((room.clone(), network_entity_id), NetworkEntityRecord {
        owner_peer_id: requester.to_string(),
        prefab_key: prefab_key.clone(),
        position,
        rotation,
        scale,
    });
    log::info!("Spawned network entity id={network_entity_id} owner={requester} room={room} prefab={prefab_key}");
    let message = SignalMessage::EntitySpawned {
        request_id,
        network_entity_id,
        owner_peer_id: requester.to_string(),
        prefab_key,
        position,
        rotation,
        scale,
    };
    if let (Some(peers), Ok(json)) = (guard.rooms.get(&room), serde_json::to_string(&message)) {
        for tx in peers.values() { let _ = tx.try_send(Message::Text(json.clone().into())); }
    }
}

async fn claim_object(state: &Arc<RwLock<RwLockState>>, requester: &str, entity_slot: u32) {
    let mut guard = state.write().await;
    let Some(room) = guard.peer_rooms.get(requester).cloned() else { return; };
    let key = (room.clone(), entity_slot);
    match guard.object_owners.get(&key) {
        Some(owner) if owner != requester => { log::warn!("Rejected ownership claim peer={requester} room={room} entity_slot={entity_slot} owner={owner}"); return; }
        Some(_) => return,
        None => { guard.object_owners.insert(key, requester.to_string()); log::info!("Granted network object ownership peer={requester} room={room} entity_slot={entity_slot}"); }
    }
    let message = SignalMessage::ObjectOwner { entity_slot, peer_id: requester.to_string() };
    if let (Some(peers), Ok(json)) = (guard.rooms.get(&room), serde_json::to_string(&message)) {
        for tx in peers.values() { let _ = tx.try_send(Message::Text(json.clone().into())); }
    }
}

async fn transfer_object(state: &Arc<RwLock<RwLockState>>, requester: &str, entity_slot: u32) {
    let mut guard = state.write().await;
    let Some(room) = guard.peer_rooms.get(requester).cloned() else { return; };
    let key = (room.clone(), entity_slot);
    let previous_owner = guard.object_owners.get(&key).cloned();
    if previous_owner.as_deref() == Some(requester) {
        return;
    }
    guard.object_owners.insert(key, requester.to_string());
    log::info!(
        "Transferred network object ownership room={room} entity_slot={entity_slot} previous_owner={} new_owner={requester}",
        previous_owner.as_deref().unwrap_or("<unclaimed>")
    );
    let message = SignalMessage::ObjectOwner {
        entity_slot,
        peer_id: requester.to_string(),
    };
    if let (Some(peers), Ok(json)) = (guard.rooms.get(&room), serde_json::to_string(&message)) {
        for tx in peers.values() {
            let _ = tx.try_send(Message::Text(json.clone().into()));
        }
    }
}

async fn relay_packet(
    state: &Arc<RwLock<RwLockState>>,
    sender: &str,
    packet: voodoo_net::ReplicationPacket,
) {
    let guard = state.read().await;
    let Some(room) = guard.peer_rooms.get(sender).cloned() else { return; };
    let entity_slot = match &packet {
        voodoo_net::ReplicationPacket::TransformSnapshot { entity_slot, .. }
        | voodoo_net::ReplicationPacket::PositionSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::RotationSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::ScaleSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::VertexAnimSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::SpriteAnimSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::MaterialSync { entity_slot, .. }
        | voodoo_net::ReplicationPacket::ApplyImpulseRpc { entity_slot, .. } => *entity_slot,
    };
    let owner_key = (room.clone(), entity_slot);
    match guard.object_owners.get(&owner_key) {
        Some(owner) if owner != sender => {
            log::warn!(
                "Rejected replication from non-owner peer={sender} room={room} entity_slot={entity_slot} owner={owner}"
            );
            return;
        }
        Some(_) => {}
        None => { log::warn!("Rejected replication before ownership grant peer={sender} room={room} entity_slot={entity_slot}"); return; }
    }
    let Some(peers) = guard.rooms.get(&room) else { return; };
    let message = SignalMessage::PeerPacket {
        peer_id: sender.to_string(),
        packet,
    };
    if let Ok(json) = serde_json::to_string(&message) {
        for (peer_id, tx) in peers {
            if peer_id != sender {
                let _ = tx.try_send(Message::Text(json.clone().into()));
            }
        }
    }
}

async fn relay_to_peer(
    state: &Arc<RwLock<RwLockState>>,
    sender: &str,
    target_peer: &str,
    message: SignalMessage,
) {
    let guard = state.read().await;
    let Some(room) = guard.peer_rooms.get(sender) else { return; };
    if let Some(target_tx) = guard.rooms.get(room).and_then(|room| room.get(target_peer)) {
        send_signal(target_tx, &message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voodoo_net::{NetTransport, NetworkSession, ReplicationPacket};

    async fn start_test_server() -> String {
        let state = Arc::new(RwLock::new(SignalingState::default()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let config = ServerConfig {
            bind: address,
            ..ServerConfig::default()
        };
        tokio::spawn(async move {
            axum::serve(listener, build_app(state, &config)).await.unwrap();
        });
        format!("ws://{}/ws", address)
    }

    async fn wait_connected(session: &NetworkSession) {
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while !session.is_connected() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("client should join the room");
    }

    async fn wait_peer_count(session: &NetworkSession, expected: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while session.connected_peers() != expected {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("room peer count should converge");
    }

    #[test]
    fn server_config_defaults_are_stable() {
        let config = ServerConfig::default();
        assert_eq!(config.bind.to_string(), "0.0.0.0:9090");
        assert_eq!(config.ws_path, "/ws");
        assert_eq!(config.health_path, "/healthz");
    }

    #[test]
    fn cli_options_override_server_defaults() {
        let config = parse_arguments(
            ServerConfig::default(),
            [
                "--bind", "127.0.0.1:9191",
                "--ws-path", "/multiplayer",
                "--health-path", "/status",
            ].into_iter().map(str::to_string),
        ).unwrap().unwrap();
        assert_eq!(config.bind.to_string(), "127.0.0.1:9191");
        assert_eq!(config.ws_path, "/multiplayer");
        assert_eq!(config.health_path, "/status");
    }

    #[test]
    fn server_config_rejects_invalid_or_conflicting_paths() {
        let invalid = parse_arguments(
            ServerConfig::default(),
            ["--ws-path", "ws"].into_iter().map(str::to_string),
        );
        assert!(invalid.unwrap_err().contains("invalid WebSocket path"));

        let conflict = parse_arguments(
            ServerConfig::default(),
            ["--health-path", "/ws"].into_iter().map(str::to_string),
        );
        assert!(conflict.unwrap_err().contains("must be different"));
    }

    #[tokio::test]
    async fn native_clients_join_room_and_relay_gameplay_packets() {
        let url = start_test_server().await;
        let mut host = NetworkSession::new();
        let mut client = NetworkSession::new();
        host.connect(&url, "native-relay-test");
        client.connect(&url, "native-relay-test");
        wait_connected(&host).await;
        wait_connected(&client).await;
        wait_peer_count(&host, 1).await;
        wait_peer_count(&client, 1).await;

        host.request_ownership(17);
        let granted = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                host.poll_events();
                if host.owns_entity(17) { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await;
        assert!(granted.is_ok(), "server should grant ownership to the first claimant");
        host.request_ownership(17);
        let granted = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                host.poll_events();
                if host.owns_entity(17) { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await;
        assert!(granted.is_ok(), "server should grant ownership to the first claimant");
        host.emit_position(17, [1.0, 2.0, 3.0]);
        let received = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let packets = client.poll_packets();
                if !packets.is_empty() { break packets; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("replication packet should be relayed");

        assert!(matches!(
            received.first(),
            Some(ReplicationPacket::PositionSync { entity_slot: 17, pos })
                if *pos == [1.0, 2.0, 3.0]
        ));
        assert_eq!(host.connected_peers(), 1);
        assert_eq!(client.connected_peers(), 1);
    }

    #[tokio::test]
    async fn remote_peer_can_take_physics_ownership_after_interaction() {
        let url = start_test_server().await;
        let mut owner = NetworkSession::new();
        let mut pusher = NetworkSession::new();
        owner.connect(&url, "physics-ownership-transfer-test");
        pusher.connect(&url, "physics-ownership-transfer-test");
        wait_connected(&owner).await;
        wait_connected(&pusher).await;
        wait_peer_count(&owner, 1).await;
        wait_peer_count(&pusher, 1).await;

        owner.request_ownership(23);
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                owner.poll_events();
                pusher.poll_events();
                if owner.owns_entity(23) { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("first peer should own the physics body");

        pusher.request_ownership_transfer(23);
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                owner.poll_events();
                pusher.poll_events();
                if pusher.owns_entity(23) && !owner.owns_entity(23) { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("server should transfer body authority to the interacting peer");

        pusher.emit_position(23, [7.0, 1.0, -2.0]);
        let received = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let packets = owner.poll_packets();
                if !packets.is_empty() { break packets; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("new owner should be allowed to replicate the body");
        assert!(matches!(
            received.first(),
            Some(ReplicationPacket::PositionSync { entity_slot: 23, pos })
                if *pos == [7.0, 1.0, -2.0]
        ));
    }

    #[tokio::test]
    async fn server_assigns_stable_network_entity_ids_and_broadcasts_spawns() {
        let url = start_test_server().await;
        let mut host = NetworkSession::new();
        let mut client = NetworkSession::new();
        host.connect(&url, "network-spawn-test");
        client.connect(&url, "network-spawn-test");
        wait_connected(&host).await;
        wait_connected(&client).await;
        wait_peer_count(&host, 1).await;
        wait_peer_count(&client, 1).await;

        let request_id = host.request_spawn(
            "PlayerCapsule", [1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0],
        ).expect("connected client should submit a valid spawn request");

        let (host_spawn, client_spawn) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            let mut host_spawn = None;
            let mut client_spawn = None;
            loop {
                for event in host.poll_events() {
                    if let voodoo_net::NetworkEvent::EntitySpawned { request_id: received, network_entity_id, owner_peer_id, prefab_key, position, .. } = event {
                        if received == request_id { host_spawn = Some((network_entity_id, owner_peer_id, prefab_key, position)); }
                    }
                }
                for event in client.poll_events() {
                    if let voodoo_net::NetworkEvent::EntitySpawned { network_entity_id, owner_peer_id, prefab_key, position, .. } = event {
                        client_spawn = Some((network_entity_id, owner_peer_id, prefab_key, position));
                    }
                }
                if host_spawn.is_some() && client_spawn.is_some() {
                    break (host_spawn.unwrap(), client_spawn.unwrap());
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("server should broadcast the spawn to every room peer");

        assert!(host_spawn.0 > 0, "network IDs are allocated by the server");
        assert_eq!(host_spawn, client_spawn, "all peers must observe identical spawn identity and data");
        assert_eq!(host_spawn.1, host.local_peer_id().expect("host peer identity"));
        assert_eq!(host_spawn.2, "PlayerCapsule");
        assert_eq!(host_spawn.3, [1.0, 2.0, 3.0]);
    }

    #[tokio::test]
    async fn matchmaking_assigns_compatible_clients_to_same_room() {
        let url = start_test_server().await;
        let mut first = NetworkSession::new();
        let mut second = NetworkSession::new();
        first.connect_matchmaking(&url, "deathmatch", "local", 2);
        second.connect_matchmaking(&url, "deathmatch", "local", 2);
        wait_connected(&first).await;
        wait_connected(&second).await;
        wait_peer_count(&first, 1).await;
        wait_peer_count(&second, 1).await;

        first.request_ownership(3);
        let granted = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                first.poll_events();
                if first.owns_entity(3) { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await;
        assert!(granted.is_ok(), "matchmaking peer should receive ownership grant");
        first.emit_position(3, [4.0, 5.0, 6.0]);
        let received = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let packets = second.poll_packets();
                if !packets.is_empty() { break packets; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.expect("matched players should share gameplay packets");
        assert!(matches!(received.first(), Some(ReplicationPacket::PositionSync { entity_slot: 3, .. })));
    }

    #[tokio::test]
    async fn joining_room_removes_peer_from_matchmaking_queue() {
        let state = Arc::new(RwLock::new(SignalingState::default()));
        let (queued_tx, _queued_rx) = mpsc::channel(16);
        let (joining_tx, _joining_rx) = mpsc::channel(16);
        let (other_tx, _other_rx) = mpsc::channel(16);

        enqueue_match(&state, "peer-1", "deathmatch", "local", 2, &queued_tx).await;
        join_room(&state, "peer-1", "private-room", &joining_tx).await;
        enqueue_match(&state, "peer-2", "deathmatch", "local", 2, &other_tx).await;

        let guard = state.read().await;
        assert_eq!(guard.peer_rooms.get("peer-1").map(String::as_str), Some("private-room"));
        assert_eq!(
            guard.rooms.get("private-room").map(|peers| peers.len()),
            Some(1)
        );
        assert_eq!(
            guard.queues.get("deathmatch|local|2").map(VecDeque::len),
            Some(1)
        );
        assert!(guard.peer_rooms.get("peer-2").is_none());
    }
}
