# Night Watch

Night Watch answers one question for Byte City Bank: **given the rules in force when this payment happened, should the bank approve it, hold it for review, or decline it?** The engine processes each simulated night in sequence, keeps balances correct when deliveries repeat or arrive late, and applies new rules to the full history of that night.

**API:** [ruet.ahmedtrooper.me](https://ruet.ahmedtrooper.me/health) · **[Operations dashboard](https://ruet-preli.vercel.app/telemetry/dashboard)** · **[Setup and operations guide](docs/README.md)**

## How one payment is decided

The risk desk writes the policy; Night Watch enforces it. Each simulated night starts with opening balances and an English ruleset. A transfer can arrive twice, a login can arrive late, and the desk can change the rules before the next payment. Each payment needs one answer within eight seconds, using the account balance and the rules in force at its sequence number.

[![Night Watch workflow: validate and order events per night, compile new rules, apply money and history changes in Rust, and save one response per sequence.](docs/night-watch-flow.png)](docs/night-watch-flow.png)

[Full-size diagram](docs/night-watch-flow.png) · [LaTeX/TikZ source](docs/night-watch-flow.tex) · [90-second video walkthrough](#90-second-video-walkthrough)

**Why did Night 0 hold the transfer?** Two logins failed within 45 minutes, and the customer's SIM was swapped 15 minutes before the transfer. The updated rule saw both earlier logins and matched `R-ATO-03` (`ACCOUNT_TAKEOVER`). The account started with **80,000 Taka**. Holding **15,000** reserved it for an analyst, leaving **65,000 available**. Replaying that transfer returns the saved `HOLD` and the same `65,000`.

## Current API

| Route | What it does |
|---|---|
| [`GET /health`](https://ruet.ahmedtrooper.me/health) | Grader health check: HTTP `200` with `{"status":"ok"}`. |
| `POST /decide` | Accepts one event and returns its decision, ordered reasons, matched rules, actions, and applicable facts and balance. |
| [`GET /health/live`](https://ruet.ahmedtrooper.me/health/live) · [`GET /health/ready`](https://ruet.ahmedtrooper.me/health/ready) | Process uptime and infrastructure readiness. The existing keep-alive can continue using liveness. |
| `POST /api/v1/ai/response-check` | Uses the audit access token to run a short test against the configured model. Open [Test AI response](https://ruet-preli.vercel.app/telemetry/dashboard#ai-response-check). |
| `POST /api/v1/ai/generate` | Operator-only text generation: sends a prompt to the configured provider and returns its reply and reported usage. |
| [`GET /api/v1/ai/connection`](https://ruet.ahmedtrooper.me/api/v1/ai/connection) | Verifies the provider's model list without generating text. |
| `GET /api/v1/audit-logs` · `GET /api/v1/audit-logs/stats` | Operator audit trail and range statistics: total requests, `/decide` volume, HTTP status distribution, `/decide` decision/error breakdown, top routes, and latency metrics. Open [Night Watch (`/decide`) logs & stats](https://ruet-preli.vercel.app/telemetry/dashboard/audit-logs/decide). |

The configured model translates new rules at session start or on a rules update. The compiler validates and caches their JSON conditions, with a local parser available on provider failure or timeout. Rust evaluates each payment and updates the ledger locally. See [decision handling and assumptions](docs/README.md#banking-decisions) for ordering, replay, and multi-rule behavior.

For DeepSeek, set `AI_PROVIDER=deepseek`, `AI_MODEL=deepseek-flash`, and `AI_API_KEY` in the Rust API environment. The other accepted provider strings are `gemini`, `anthropic`, and `openai`. See the [operator guide](docs/README.md#ai-provider-configuration) for setup, expected responses, audit views, and a typed JSON example.
