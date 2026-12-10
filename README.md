# Night Watch

Night Watch is being built to answer one question for Byte City Bank: **given the rules in force when this payment happened, should the bank approve it, hold it for review, or decline it?** The decision engine must process each simulated night in sequence, keep balances correct when deliveries repeat or arrive late, and apply rule changes without losing earlier history.

**Public API:** [ruet.ahmedtrooper.me](https://ruet.ahmedtrooper.me/health) · **[Setup, configuration and operations](docs/README.md)**

![Night Watch request flow: health checks and the dashboard provider test go through the Rust API. The planned decision path orders events by night before applying rules and updating the ledger.](docs/night-watch-flow.png)

[Diagram source (LaTeX/TikZ)](docs/night-watch-flow.tex)

## Current API

| Route | What it does |
|---|---|
| [`GET /health`](https://ruet.ahmedtrooper.me/health) | Grader health check: HTTP `200` with `{"status":"ok"}`. |
| [`GET /health/live`](https://ruet.ahmedtrooper.me/health/live) · [`GET /health/ready`](https://ruet.ahmedtrooper.me/health/ready) | Process uptime and infrastructure readiness. The existing keep-alive can continue using liveness. |
| [`GET /api/v1/ai/connection`](https://ruet.ahmedtrooper.me/api/v1/ai/connection) | Checks the server's provider credentials and configured model. Also available as **Test AI connection** in the dashboard's **AI & Auth** view. |

**`POST /decide` is pending.** It is the next grader endpoint: one banking event in, one synchronous decision out. The current release provides the health contract, server-side model clients, and audited connection checks.

For DeepSeek, set `AI_PROVIDER=deepseek`, `AI_MODEL=deepseek-flash`, and `AI_API_KEY` in the Rust API environment. The other accepted provider strings are `gemini`, `anthropic`, and `openai`. See the [operator guide](docs/README.md#ai-provider-configuration) for setup, expected responses, audit views, and a typed JSON example.
