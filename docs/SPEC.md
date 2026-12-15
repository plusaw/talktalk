# talktalk — specification

## Product

talktalk is a **1-to-1 anonymous chat**. Opening the site puts you straight into a room; the app immediately looks for another visitor and pairs the two of you at random. There is no landing page, no "start" button, no account, no username, and no password.

Inspired by twostrangers.pages.dev: one tap-free step to a private conversation with a real person somewhere else. Messages are **relayed in memory only** — never written to a database, a log, or disk.

## User journey

1. Open `/`. The chat shell renders on first paint with a "Finding someone…" state.
2. The browser calls `GET /api/room` every 1.2s. The first call enqueues a random anonymous session.
3. When two people are waiting, they are paired into a private room. Both UIs switch to "connected" and show the other person's country.
4. Type a message and press Enter (or Send). It appears locally at once and on the other side on their next poll.
5. **New stranger** discards the room and finds another partner. The person you left is notified on their next poll and re-queued.
6. Closing the tab sends a `pagehide` beacon so the other person is released immediately. If a browser goes silent, the partner is considered gone after 20 seconds.
7. Nobody can rejoin the same partner immediately after skipping or leaving.

## Design

- Flat, low-chrome interface: solid surfaces, thin borders, one monochrome accent.
- No liquid glass, blur, specular effects, ambient blobs, glass toggle, or decorative frame.
- Desktop: centered card with peer header, scrollable thread, composer. Mobile: full-height card with the same order.
- Country shown as a flag emoji plus a readable name. Unknown codes render as "somewhere".
- No third-party scripts, fonts, analytics, or network calls.

## API

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/room?after=<id>` | Poll/enter. Returns `{ status, roomId, partner, messages, notice, waiting }`. Sets the anonymous `tt_sid` cookie on first visit. |
| `POST` | `/api/room/message` | Relay a message: `{ body, after, country }`. Requires an active pair. |
| `POST` | `/api/room/next` | Leave the current pair and match again: `{ country }`. |
| `POST` | `/api/room/leave` | Best-effort disconnect beacon. |
| `GET` | `/api/health` | Health check. |

Message bodies are trimmed, limited to 500 characters, and stripped of control characters. Each session is rate-limited to 12 messages/minute. Cross-site POSTs are rejected.

## Privacy and security

- The only cookie is a random `tt_sid` (`HttpOnly`, `SameSite=Lax`, `Secure` in production). It is used solely to identify your own messages and your queue entry.
- No IP address, name, email, or account is collected. A coarse two-letter country code comes from Cloudflare's `CF-IPCountry` header, with an optional browser-locale hint for local development.
- Rooms, queues, and messages live only in process memory. Nothing is persisted. A room is dropped when either person leaves.
- Strict CSP, `nosniff`, frame denial, referrer policy, and HSTS (in production) are set on every response.
- Assets use content-hashed `?v=` URLs with immutable caching.

## Deployment

Single Rust binary (Axum) with static assets embedded at compile time. Docker image published to `ghcr.io/plusaw/talktalk:latest` by GitHub Actions; Dokploy runs one replica with `PUBLIC_URL=https://talk.gigsourcehub.app` and `PORT=3000`. No database volume is required.

## Acceptance criteria

- `/` opens the chat immediately; no landing page or account forms anywhere.
- Two browsers are matched automatically and see each other's country.
- A message sent by one arrives on the other side; a third visitor sees nothing.
- `New stranger` and tab close release both people; nobody is paired with their immediate previous partner.
- No message text is present in any file on disk.
- No console errors (beyond expected signed-out probes), no third-party requests, no horizontal scroll down to 320px.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` all pass.
