# Voodoo Dedicated Server

`voodoo-signaling` is the standalone, headless Voodoo multiplayer server.
It has no editor, renderer, windowing, or GPU dependency. Native and browser
clients use the shared `voodoo-net` protocol.

## Build and run

From the `voodoo-rust` workspace:

```sh
cargo build -p voodoo-signaling --release
cargo run -p voodoo-signaling --release
```

The default listener is `0.0.0.0:9090`, with the WebSocket endpoint at
`/ws` and the health endpoint at `/healthz`.

```sh
# Listen on a chosen interface and port
voodoo-signaling --bind 0.0.0.0:9191

# Customize both HTTP paths
voodoo-signaling --bind 127.0.0.1:9191 --ws-path /multiplayer --health-path /status

# Check server health
curl http://127.0.0.1:9191/healthz
```

## Configuration

Command-line options override environment variables. Environment variables
override built-in defaults.

| Setting | Environment variable | Default |
| --- | --- | --- |
| Listen address | `VOODOO_SERVER_BIND` | `0.0.0.0:9090` |
| WebSocket path | `VOODOO_SERVER_WS_PATH` | `/ws` |
| Health path | `VOODOO_SERVER_HEALTH_PATH` | `/healthz` |

Available command-line options are `--bind` (or `--listen`), `--ws-path`,
`--health-path`, and `--help`.

## Public WSS deployment

The server currently provides plain HTTP/WebSocket transport. For public
Internet deployment, terminate TLS at a reverse proxy such as Caddy or nginx
and proxy HTTP requests and WebSocket upgrades to the server's local listener.
The external WSS port is configurable at the proxy; it does not have to be
443. Keep the backend listener private when the proxy is on the same host.

Example topology:

```
Voodoo native / browser clients
             |
          wss://
             |
      Caddy or nginx
       TLS termination
             |
       ws://127.0.0.1:9090
             |
     voodoo-signaling
```

## Lifecycle

Ctrl+C and SIGTERM request graceful HTTP server shutdown. The server prints
its effective listener and endpoint paths on startup. Use the health endpoint
for process supervision and load-balancer checks.

## Current scope

This MVP provides WebSocket room membership, matchmaking, packet relay, and
WebRTC signaling exchange. It is a relay/signaling service, not yet an
authoritative game simulation. Stable network identities, ownership, physics
authority, persistent sessions, authentication, and rate limiting are planned
as later networking milestones.
