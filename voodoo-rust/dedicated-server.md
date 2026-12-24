# Voodoo Dedicated Server

**Host multiplayer sessions without running the Voodoo Editor or renderer.**

The dedicated server is the standalone `voodoo-signaling` application. It is
headless: no editor window, rendering pipeline, GPU, or game client is required.
Native and browser clients connect through the shared `voodoo-net` protocol.

Running from editor:
> <img src="../screenshots/starting-dedicated-server-from-editor.png" alt="Windows" width="600"/>


## Quick start

Run these commands from the `voodoo-rust/` workspace directory:

```sh
cargo build -p voodoo-signaling --release
cargo run -p voodoo-signaling --release
```

By default, the server listens on `0.0.0.0:9090`:

- **WebSocket:** `ws://<server-host>:9090/ws`
- **Health check:** `http://<server-host>:9090/healthz`

Check it locally:

```sh
curl http://127.0.0.1:9090/healthz
```

or powershell check port:
```powershell
Get-NetTCPConnection -LocalPort 9090 -State Listen -ErrorAction SilentlyContinue
```

## What it does

- Creates and tracks multiplayer rooms and peer membership.
- Relays replication packets between peers in the same room.
- Assigns rooms through matchmaking queues.
- Exchanges WebRTC signaling messages for connection setup.

**Important architecture detail:** this server is currently a room, relay, and
signaling service. It does not run the game simulation, own authoritative
physics, or act as an anti-cheat authority. Gameplay replication and peer
ownership are handled by the client networking/runtime architecture.

## Configuration

Command-line options override environment variables; environment variables
override the defaults.

| Setting | Environment variable | Default |
| --- | --- | --- |
| Listen address | `VOODOO_SERVER_BIND` | `0.0.0.0:9090` |
| WebSocket path | `VOODOO_SERVER_WS_PATH` | `/ws` |
| Health path | `VOODOO_SERVER_HEALTH_PATH` | `/healthz` |

Example: listen on another port and use custom paths:

```sh
voodoo-signaling --bind 0.0.0.0:9191 --ws-path /multiplayer --health-path /status
```

Available options: `--bind` (alias `--listen`), `--ws-path`,
`--health-path`, and `--help`.

## Public deployment (WSS)

The server currently exposes plain HTTP and WebSocket. For public Internet
access, place Caddy, nginx, or another reverse proxy in front of it:

```text
Voodoo clients -- wss://your-domain -- TLS reverse proxy -- ws://127.0.0.1:9090
```

Terminate TLS at the proxy and forward WebSocket upgrades to the server.
The external WSS port can be any port supported by your proxy; it does not
have to be 443. Keep the backend listener private when the proxy runs on the
same machine.

## Logs and shutdown

On Windows PowerShell, create a log folder and capture both output streams:

```powershell
New-Item -ItemType Directory -Force logs | Out-Null
cargo run -p voodoo-signaling --release *> logs/dedicated-server.log
```

On Linux/macOS:

```sh
mkdir -p logs
cargo run -p voodoo-signaling --release > logs/dedicated-server.log 2>&1
```

The server prints its effective listener and endpoint paths at startup.
Ctrl+C and SIGTERM request graceful shutdown. Use `/healthz` for process
supervision and load-balancer health checks.
