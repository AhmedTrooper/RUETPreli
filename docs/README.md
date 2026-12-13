# Night Watch: setup and operations

[Project overview and architecture diagram](../README.md) · [LaTeX diagram source](night-watch-flow.tex)

Run the commands below from the repository root. The production Rust API is at **https://ruet.ahmedtrooper.me**. Local development uses `http://localhost:8080` for the API and `http://localhost:3000` for the dashboard.

## Health checks

| Route | Purpose |
|---|---|
| `GET /health` | Night Watch grader probe. HTTP `200`, `application/json`, exactly `{"status":"ok"}`. |
| `GET /health/live` | Process liveness and uptime. Use this lightweight route for the external 10-minute keep-alive. |
| `GET /health/ready` | Reports PostgreSQL, Redis, NATS and S3 connectivity. HTTP `200` when ready, `503` when degraded. |

```bash
curl -i https://ruet.ahmedtrooper.me/health
curl -i https://ruet.ahmedtrooper.me/health/live
curl -i https://ruet.ahmedtrooper.me/health/ready
```

## Banking decisions

Post one event object to `POST /decide`. In the external practice file, send `deliveries[i].event`; `wave`, `status` and `body` belong to the test runner. The API returns a direct JSON body. A successful non-money event returns `{"decision":"ACK","reason_codes":["NONE"],"matched_rules":[],"actions":[]}`. Money events also include `balance_after` and an explanation. Events that reach the rule engine report the built-in facts and features referenced by all enabled rules.

Each `session_id` has its own ordered queue, ledger, rule set and history. Identical retries get the original response; a different payload for an already received sequence returns `409 PAYLOAD_MISMATCH`. A late delivery for a skipped slot gets `409 STALE_SEQ`. Validation errors return `400` and leave the slot free. Run **one API replica** during a night: session state is in memory and a process restart loses it. The PostgreSQL audit log records exchanges but is not used to reconstruct sessions.

A successful `RULES_UPDATE` replaces the previous rules. History is kept so newly referenced features see earlier activity. At session start and on update, the compiler batches uncached enabled rules for the configured model. Rust validates condition trees and gives the published decision words precedence over the model. For a paraphrased decision such as “refer it to the analysts”, the model's reason, freeze and stop fields must agree with the explicit text. An omitted reason or stop instruction does not receive a default. After one retry for invalid model output within the 5.5-second shared budget, the local parser handles any remaining rules. A compilation failure returns `422 COMPILATION_FAILED` and consumes the sequence: the old rules stay active on update, or the opening default applies after a failed start.

**Interpretation of unspecified cases:** enabled rules run by ascending priority and then ID until a matching stop. Among multiple matches we take `DECLINE` over `HOLD` over `APPROVE`; emit distinct non-`NONE` reasons in match order, or `["NONE"]` if empty. When a gap expires, the queue skips the whole missing range before the lowest waiting sequence. These choices are covered by tests; the supplied practice night does not establish them as official tie-breaks.

To replay the practice deliveries without copying the organizer's files into this repository:

```bash
NIGHT_WATCH_FIXTURE=/path/to/Night_Watch_Night_0.json CARGO_BUILD_JOBS=2 make test-rust
```

Open `/decide` traffic, range totals, and status distribution charts in the dashboard under **Audit Logs → Night Watch** (`/telemetry/dashboard/audit-logs/decide`), or pick `/decide` directly from the quick-route selector in **All requests**.

## AI provider configuration

Set these **three variables on the Rust API service** (Railway in production, the root `.env` locally). Use the API key for the selected provider. The provider is optional for startup and all health checks.

| Variable | Value |
|---|---|
| `AI_PROVIDER` | `deepseek`, `gemini`, `anthropic`, or `openai`. This selects the matching Rig provider module. |
| `AI_MODEL` | The model ID listed by that provider for your key; for example, `deepseek-flash`. |
| `AI_API_KEY` | The provider's secret key. Store it in the API service's environment, never in Git or a `NEXT_PUBLIC_*` variable. |

Open [AI response check on the dashboard](https://ruet-preli.vercel.app/telemetry/dashboard#ai-response-check), enter the **audit access token** (`AUDIT_LOG_TOKEN`), and select **Test AI response**. The API sends a fixed short prompt to the configured model and returns its actual text along with `provider` and `model`. It accepts one manual probe per 15 seconds per process; the cooldown is separate from rule compilation. The provider API key remains on the server. The same card is available in [AI & Auth](https://ruet-preli.vercel.app/telemetry/dashboard/ai#ai-response-check).

```bash
curl -i https://ruet.ahmedtrooper.me/api/v1/ai/connection
curl -i -X POST -H "Authorization: Bearer $AUDIT_LOG_TOKEN" \
  https://ruet.ahmedtrooper.me/api/v1/ai/response-check
```

The `GET` probe requests the provider's model list without spending completion tokens. Success is HTTP `200`, for example `{"status":"connected","provider":"deepseek","model":"deepseek-flash"}`. An incomplete configuration or unlisted model returns `503`; a rejected key or provider failure returns `502`; a timeout returns `504`. After changing Railway variables, verify against the running deployment. For a separately deployed dashboard, set `NEXT_PUBLIC_API_URL=https://ruet.ahmedtrooper.me` at web build time.

Both probes appear under [Audit Logs → AI](https://ruet-preli.vercel.app/telemetry/dashboard/audit-logs/ai); health requests appear under **Health Checks**. Authorization headers are excluded from audit logs. The dashboard probe and the legacy `/api/v1/ai/generate` route require the operator token; the grader routes and model list check remain public.

`POST /api/v1/ai/generate` accepts a JSON `prompt` and optional `temperature` (0–2). Omit `model` or pass the configured `AI_MODEL`. It returns the provider's `text`, `model`, measured `execution_time_ms` and `tokens_used` (`null` if usage was not reported). Provider errors return an HTTP error rather than generated text.

### Calling the provider from Rust

[`AiClient`](../api/src/features/ai/client.rs) offers `generate_text` and `generate_json::<T>` with a six-second provider deadline. Pass instructions separately from the input data. The JSON method sends the response type's schema and deserializes the answer into that type; incomplete and wrongly typed replies return an error. For example, inside an API handler with `state: AppState`:

```rust
use hackathon::features::ai::{client::AiClient, dto::CompletionInput};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
struct Threshold { minimum: u64 }

let client = AiClient::from_config(&state.config.ai)?;
let input = CompletionInput {
    system_instructions: Some("Read the inventory note.".into()),
    payload: Some(serde_json::json!({"note": "Reorder at 72 units."})),
    response_instructions: Some("Use the whole number of units for minimum.".into()),
    ..Default::default()
};
let threshold: Threshold = client.generate_json(&input).await?;
```

---

## System Architecture & Features

### Backend Engine (`api/`)
- **Runtime & Web Framework**: Tokio multi-threaded asynchronous runtime paired with Axum 0.8.
- **Relational Storage**: PostgreSQL powered by SQLx connection pooling and automatic schema initialization.
- **Cache & Event Streaming**: Redis 7 multiplexed connection manager with key-value caching and Redis Stream event workers.
- **Distributed Pub/Sub**: NATS JetStream messaging for decoupled microservice communication.
- **Cloud Object Storage**: AWS S3 integration with RustFS support, automated bucket provisioning, and secure presigned URL generation.
- **Real-Time Signaling**: Full-duplex WebSocket hub for WebRTC peer signaling and live data transfer.
- **Authentication & Security**: Production-grade JWT access token issuance (15-min exp) and bcrypt hashing.
- **Model access**: Rig clients use the configured provider for text, typed JSON and dashboard connection checks.
- **Dedicated Servers Subsystem**: Decoupled HTTP/WebSocket server runners and background worker daemons.
- **Configurable CORS Layer**: Configured via environment variable (`CORS_ALLOWED_ORIGINS`) with wildcard (`*` / `any`) and comma-separated origin parsing.
- **Production Observability**: Leveled logging with `tracing-subscriber`, request ID propagation (`x-request-id`), timeouts, and compression.
- **API Audit Trail**: PostgreSQL records request and response payloads, status codes, and timing for review in the dashboard or export to JSONL.
- **Global Error Handling**: Centralized `AppError` type converting subsystem failures into structured JSON responses without crashing or leaking secrets.
- **Modular Vertical Slices**: Self-contained feature folders (`features/items/`, `features/storage/`, `features/rtc/`, `features/auth/`, `features/ai/`) scalable to 1,000+ files and 10,000 features.

### Frontend Dashboard (`web/`)
- **Modern Interface**: Next.js 16 (App Router) with React 19 and Tailwind CSS v4.
- **Responsive Viewports**: The landing page, dashboard, and audit viewer share a fluid layout that scales from phones and tablets to desktop, 2K, 4K, and 8K. Panel forms adapt to the available card width.
- **Dashboard Navigation**: The operations dashboard lives at `/telemetry/dashboard`. Its sidebar links to the workspace views and request types, and becomes a keyboard-accessible drawer on smaller screens.
- **Theme & Palette Engine**: Deep Carbon with the blue Cosmic Nebula gradient by default, with saved palette and gradient selections in dark and light modes.
- **Feature-Sliced Design (FSD)**: Domain-driven feature slices (`features/items-crud/`, `features/auth/`, `features/ai-agent/`, `features/object-storage/`, etc.) keeping `app/page.tsx` thin and decoupled.
- **Styling & Components**: Radix UI primitives, shadcn component system (Card, Badge, Input, Textarea, Tabs, ScrollArea, Tooltip, Avatar, Dialog), and `@hugeicons/react` iconography.
- **State Management**: Zustand store (`useAppStore`) managing live service connectivity, records, streams, demo telemetry data, and notifications.
- **Data Validation**: Zod schemas for input validation and API contract guarantees.
- **Motion Animations**: A staggered landing headline, drifting gradients, and workspace transitions that respect the system reduced-motion setting.
- **Fault-Tolerant UI**: Custom `ApiError` handling and React `ErrorBoundary` preventing blank-screen crashes.
- **Strictly Bun Runtime**: Fast dependency installation, test runner, dev server, and production builds.

### Infrastructure (`docker-compose.yml`)
- Containerized PostgreSQL 16, Redis 7, NATS with JetStream, and RustFS object storage with health checks and persistent storage volumes.

---

## Directory Layout

```text
├── Makefile                   # Developer and container lifecycle targets
├── docker-compose.yml         # PostgreSQL, Redis, NATS, and RustFS definitions
├── .env.example               # Secure environment variables configuration
├── .gitignore                 # Root wildcard patterns for build artifacts and secrets
├── CLAUDE.md                  # Development guidelines, pre-commit pipelines, and standards
├── README.md                  # Project overview and rendered architecture diagram
├── docs/                      # Operations guide and LaTeX diagram source
├── api/                       # Axum Rust Backend (Vertical Slice Architecture)
│   ├── Dockerfile
│   ├── Cargo.toml
│   └── src/
│       ├── core/              # Config, global AppError, AppState, security, telemetry
│       ├── infra/             # SQLx PostgreSQL, Redis, NATS, AWS S3 drivers
│       ├── servers/           # HTTP server and background worker daemon runners
│       ├── features/          # Self-contained feature slices (handlers, DTOs, routes)
│       │   ├── health/
│       │   ├── auth/
│       │   ├── ai/
│       │   ├── items/
│       │   ├── cache/
│       │   ├── streams/
│       │   ├── nats_pubsub/
│       │   ├── storage/
│       │   └── rtc/
│       ├── lib.rs             # Router assembly and middleware stack
│       └── main.rs            # Multi-subsystem initialization and graceful shutdown
└── web/                       # Next.js Frontend (Feature-Sliced Design)
    ├── Dockerfile
    ├── package.json
    ├── app/                   # Next.js App Router (landing page and /telemetry/dashboard)
    ├── features/              # Feature modules (UI, hooks, actions)
    │   ├── service-status/
    │   ├── auth/
    │   ├── ai-agent/
    │   ├── items-crud/
    │   ├── cache-manager/
    │   ├── stream-events/
    │   ├── nats-pubsub/
    │   ├── object-storage/
    │   └── realtime-signaling/
    ├── hooks/                 # Reusable hooks (useWebRTC)
    ├── lib/                   # Schemas (Zod), Store (Zustand), ApiError
    ├── components/            # UI components and ErrorBoundary
    └── test/                  # Automated Bun test suites
```

---

## Quickstart

### Prerequisites
- [Rust](https://www.rust-lang.org/) (latest stable)
- [Bun](https://bun.sh/) (strictly Bun runtime)
- [Docker](https://www.docker.com/) & Docker Compose
- GNU Make

### Setup & Run

1. **Initialize Environment**:
   ```bash
   make setup
   ```
   Creates the local `.env` configuration file from `.env.example`.

2. **Start Infrastructure Services**:
   ```bash
   make docker-up
   ```
   Spins up PostgreSQL, Redis, NATS, and RustFS in the background.

3. **Launch Backend API**:
   ```bash
   make dev-api
   ```
   The backend starts at `http://localhost:8080`.

4. **Launch Frontend Dashboard**:
   ```bash
   make dev-web
   ```
   Open [the operations dashboard](http://localhost:3000/telemetry/dashboard).

## NATS on Railway

To connect a Render API to one Railway NATS broker, add a Railway service using the `nats:2.11-alpine` Docker image. In Railway, set `PORT=8080` and set `NATS_AUTH_TOKEN` to a value generated with `printf 'nats_%s\n' "$(openssl rand -hex 32)"`. Set `NATS_CONFIG` to this multiline value:

```conf
listen: "0.0.0.0:4222"
authorization {
  token: $NATS_AUTH_TOKEN
}
websocket {
  listen: "0.0.0.0:8080"
  no_tls: true
}
jetstream {}
```

Set the Railway service's custom start command to:

```bash
/bin/sh -c 'printf "%s\n" "$NATS_CONFIG" > /tmp/nats.conf && exec nats-server -c /tmp/nats.conf'
```

Generate a Railway public domain targeting port `8080`. Railway terminates HTTPS and forwards the WebSocket traffic to the broker. Set the Render API's `NATS_URL` to `wss://<railway-domain>` and `NATS_AUTH_TOKEN` to the same token, then redeploy the API. `/health/ready` reports the NATS connection status.

## Object Storage on Railway

Docker Compose runs RustFS for S3-compatible storage because MinIO's community images are no longer published. RustFS serves the S3 API on `9000` and its console on `9001`, so the existing S3 client and `S3_*` variables keep working.

To host it on Railway:

1. Add a service using the `rustfs/rustfs:latest` Docker image.
2. Mount a volume at `/data`. RustFS runs as UID `10001`; set `RAILWAY_RUN_UID=0` so it can write to the volume.
3. Set `RUSTFS_VOLUMES=/data`, `RUSTFS_ADDRESS=0.0.0.0:9000`, and credentials from `openssl rand -hex 16`:
   ```env
   RUSTFS_ACCESS_KEY=<access key>
   RUSTFS_SECRET_KEY=<secret key>
   ```
4. Generate a public domain targeting port `9000`. Keep `9001` private unless you need the console.
5. Set these values on the API service:
   ```env
   S3_ENDPOINT=https://<rustfs-domain>
   S3_REGION=us-east-1
   S3_BUCKET=hackathon-bucket
   S3_ACCESS_KEY=<access key>
   S3_SECRET_KEY=<secret key>
   S3_FORCE_PATH_STYLE=true
   ```

The API creates the bucket on first use, so no separate setup container is needed in the cloud. `/health/ready` reports `"s3":"connected"` when the endpoint and credentials are correct.

## API Audit Logs

The API creates `api_audit_logs` at startup and writes one row per HTTP exchange that reaches the API, including errors and preflight requests. Each row carries a UTC timestamp, method, path, request ID, selected headers, HTTP status, and latency. An exchange canceled before a response has no status code.

- The request and response JSONB fields preserve the original body text, including JSON formatting. Non-text bytes are stored as Base64. Each body has a **64 KiB** capture limit; larger bodies are marked truncated and unread or disconnected streams are marked incomplete. Responses are captured before HTTP compression. WebSocket upgrades record the HTTP exchange.
- Authorization and cookie headers are excluded. Sensitive query strings, login bodies, signed download responses, and audit viewer bodies are omitted.
- Inserts run in the background without delaying responses for a database write. On graceful shutdown, the API gives the queue up to five seconds to drain. A crash, full queue, or extended database outage can leave gaps.

**View logs & range statistics:** Open the [request-type catalog](http://localhost:3000/telemetry/dashboard/audit-logs) or pick a type from the sidebar, including [Night Watch](http://localhost:3000/telemetry/dashboard/audit-logs/decide) for `/decide` traffic and [Redis](http://localhost:3000/telemetry/dashboard/audit-logs/redis) for cache and stream requests. **Other Requests** covers endpoints outside the listed groups, and **All requests** opens the complete audit trail with one-click quick-route pills (`/decide`, `/health`, `/api/v1/ai`, etc.). Each audit view queries `/api/v1/audit-logs/stats` across the active date range and filters to display total request count, `/decide` share, `2xx`/`4xx`/`5xx` rates, average/P95/max latency, an interactive HTTP status distribution graph, `/decide` decision and validation code bars, and top route volume alongside paginated request details.

Set `AUDIT_LOG_TOKEN` in the API environment to a value generated with `openssl rand -hex 32`, then restart the API. Enter that token in any request view. You can filter by path, method, status, request ID, or time range; sort by time or latency; and select **View details** to inspect stored headers and bodies. With the token unset, recording continues and the viewer stays locked.

**Export to JSONL** from the local PostgreSQL container:

```bash
docker compose exec -T postgres psql -U postgres -d hackathon -XAt \
  -c 'SELECT row_to_json(log) FROM api_audit_logs AS log ORDER BY created_at, id' \
  > ~/api-audit.jsonl
```

---

## Commands Reference

| Command | Description |
| :--- | :--- |
| `make help` | View available commands |
| `make setup` | Initialize local `.env` configuration |
| `make docker-up` | Start all infrastructure containers in the background |
| `make docker-down` | Stop all running infrastructure containers |
| `make docker-logs` | Stream logs from infrastructure containers |
| `make docker-erase` | Remove containers, networks, volumes, and orphans (retains images) |
| `make destroy` | Erase containers/volumes and kill processes on dev-api (8080) and dev-web (3000) |
| `make dev-api` | Run backend API server |
| `make dev-web` | Run frontend web application with Bun |
| `make dev` | Start infrastructure and display dev instructions |
| `make test-rust` | Run backend Rust test suite |
| `make test-web` | Run frontend TypeScript test suite with Bun |
| `make test` | Run both Rust and TypeScript tests |
| `make fmt-rust` | Format Rust codebase (`cargo fmt`) |
| `make check-rust` | Run sequential Rust checks (`test` -> `fmt` -> `clippy` -> `check`) |
| `make check-web` | Run TypeScript quality pipeline (`test` -> `build` -> `lint`) |
| `make check` | Run complete verification across backend and frontend |
| `make build` | Compile release binaries and production web bundle |
| `make clean` | Remove compiler and build artifacts |

---

## Service Endpoints & Ports

| Service | Port | Local Address / Connection String |
| :--- | :--- | :--- |
| **API Server (Axum)** | `8080` | `http://localhost:8080` |
| **Web Dashboard (Next.js)** | `3000` | `http://localhost:3000` |
| **PostgreSQL Database** | `5432` | `postgres://postgres:postgres@localhost:5432/hackathon` |
| **Redis Server** | `6379` | `redis://localhost:6379` |
| **NATS JetStream** | `4222` | `nats://localhost:4222` (Monitor: `http://localhost:8222`) |
| **RustFS (S3 API)** | `9000` | `http://localhost:9000` |
| **RustFS Console** | `9001` | `http://localhost:9001` (User and password: `S3_ACCESS_KEY` / `S3_SECRET_KEY`) |

---

## Verification & Quality

Before any changes are committed, all code must pass the verification pipelines:
- Every feature or bug fix must include automated tests.
- All tests must pass prior to quality checks.
- Rust checks must pass `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo check`.
- Set `TEST_DATABASE_URL` when running `cargo test` to include the PostgreSQL audit integration test. It uses temporary tables.
- Frontend checks must pass `bun test`, `bun run build`, and `bun run lint`.
- BrowserOS neo can verify the layouts, keyboard navigation, and reduced-motion setting at phone, tablet, desktop, 2K, 4K, and 8K sizes.
- See [CLAUDE.md](../CLAUDE.md) for full development policies and commit standards. On a laptop, `CARGO_BUILD_JOBS=2 make check` limits Cargo to two jobs.
