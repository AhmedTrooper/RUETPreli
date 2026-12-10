# Night Watch

Night Watch answers one question for Byte City Bank: **given the rules in force when this payment happened, should the bank approve it, hold it for review, or decline it?** The engine processes each simulated night in sequence, keeps balances correct when deliveries repeat or arrive late, and applies new rules to the full history of that night.

**API:** [ruet.ahmedtrooper.me](https://ruet.ahmedtrooper.me/health) · **[Operations dashboard](https://ruet-preli.vercel.app/telemetry/dashboard)** · **[Setup and operations guide](docs/README.md)**

![Night Watch request flow: the dashboard checks the configured model through the Rust API. Banking events are ordered by night before the engine applies rules and updates the ledger.](docs/night-watch-flow.png)

[Diagram source (LaTeX/TikZ)](docs/night-watch-flow.tex)

## Current API

| Route | What it does |
|---|---|
| [`GET /health`](https://ruet.ahmedtrooper.me/health) | Grader health check: HTTP `200` with `{"status":"ok"}`. |
| `POST /decide` | Accepts one event and returns its decision, ordered reasons, matched rules, actions, and applicable facts and balance. |
| [`GET /health/live`](https://ruet.ahmedtrooper.me/health/live) · [`GET /health/ready`](https://ruet.ahmedtrooper.me/health/ready) | Process uptime and infrastructure readiness. The existing keep-alive can continue using liveness. |
| `POST /api/v1/ai/response-check` | Uses the audit access token to run a short test against the configured model. Open [Test AI response](https://ruet-preli.vercel.app/telemetry/dashboard#ai-response-check). |
| [`GET /api/v1/ai/connection`](https://ruet.ahmedtrooper.me/api/v1/ai/connection) | Verifies the provider's model list without generating text. |

The configured model translates new rules at session start or on a rules update. The compiler validates and caches their JSON conditions, with a local parser available on provider failure or timeout. Rust evaluates each payment and updates the ledger locally. See [decision handling and assumptions](docs/README.md#banking-decisions) for ordering, replay, and multi-rule behavior.

For DeepSeek, set `AI_PROVIDER=deepseek`, `AI_MODEL=deepseek-flash`, and `AI_API_KEY` in the Rust API environment. The other accepted provider strings are `gemini`, `anthropic`, and `openai`. See the [operator guide](docs/README.md#ai-provider-configuration) for setup, expected responses, audit views, and a typed JSON example.
