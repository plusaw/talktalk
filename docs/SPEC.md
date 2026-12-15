# talktalk — Product & Technical Specification

**Version:** 2.0 (direct-to-chat MVP)  
**Status:** Approved for build  
**Product:** talktalk — anonymous chat, right now  
**Live URL:** <https://talk.gigsourcehub.app>  
**Repository:** <https://github.com/plusaw/talktalk>  
**Container image:** `ghcr.io/plusaw/talktalk`

---

## 1. Summary

talktalk is a tiny anonymous chat room. Open the site and you are already in the conversation: no sign-up, no username, no password, no landing page.

> **No account. No name. Just people.**

Each message is labelled only with a coarse country code, so you can see where the people talking right now are from. No name, email, IP address, or browser fingerprint is ever stored.

The visual direction stays the same as before: a warm-white editorial canvas, oversized black typography, and Apple-style **liquid glass** surfaces. Glass is a progressive enhancement; one switch turns every heavy effect off and leaves a crisp, flat, equally complete product.

---

## 2. The four changes that define v2

| # | Change | Acceptance |
|---|--------|------------|
| C1 | No “grilled” wording | No product copy, page title, README, or generated image uses the word *grilled*. The app name is **talktalk**. |
| C2 | No username / password | No account routes, no login form, no password field, no credential storage. Opening the site is enough to chat. |
| C3 | Straight into chat | `/` renders the chat room immediately. There is no hero landing page, no “claim a page” CTA, and no onboarding step. |
| C4 | Countries of connected people | A live panel lists the countries of everyone currently connected, plus a “you” row. Presence expires after 60 seconds of silence. |

---

## 3. User flows

### 3.1 Chat

1. Visitor opens `https://talk.gigsourcehub.app` → sees the room and recent messages immediately.
2. They type a message and press Enter (or Send). It appears in the room with their coarse country flag.
3. Every 3 seconds the room pulls new messages. The panel updates every 10 seconds.
4. A heartbeat every 20 seconds keeps the visitor in the “here now” count.
5. Nothing asks who they are. There is no sign-in path anywhere.

### 3.2 Privacy

`/privacy` states exactly what is stored: message text, coarse country code, and a random in-memory session id that expires after a minute of silence.

---

## 4. Functional requirements

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-C1 | Post message | `POST /api/chat/messages` `{body, country?}` → 201 message; 1–500 chars after trim |
| FR-C2 | Read messages | `GET /api/chat/messages?limit=&before=` → newest-first page, reversed for display; `hasMore` flag |
| FR-C3 | Own messages | Server marks messages from the current session with `mine: true` |
| FR-C4 | Rate limit | 12 messages per minute per session → 429 + `Retry-After` |
| FR-C5 | Presence ping | `POST /api/presence/ping` sets a random `tt_sid` cookie and records a country |
| FR-C6 | Presence list | `GET /api/presence` → `{countries:[{country,count}], total, you}` |
| FR-C7 | Country source | Cloudflare `CF-IPCountry` wins; otherwise a validated two-letter browser hint; otherwise `XX` |
| FR-C8 | No identity | No IP, user agent, cookie other than `tt_sid`, or fingerprint is written to disk |
| FR-C9 | Lite mode | Glass toggle persists in `localStorage`; off = no `backdrop-filter`, no animation |
| FR-C10 | Responsive | No horizontal scroll at 320px; chat usable at 390×844 and 1440×1000 |

---

## 5. Data model

SQLite, WAL mode, one file.

```sql
messages (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  body       TEXT NOT NULL DEFAULT '',
  country    TEXT NOT NULL DEFAULT 'XX',
  sid_hash   TEXT NOT NULL DEFAULT '',
  system     INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_messages_id ON messages(id DESC);
```

Presence lives only in memory: `HashMap<session_id, (country_code, last_seen)>` with a 60-second TTL. The session id is a 256-bit random token; only its SHA-256 hash is attached to messages so a client can tell which bubbles are theirs.

Three welcome messages are seeded on an empty database.

---

## 6. API

| Method | Path | Body | Result |
|--------|------|------|--------|
| GET | `/api/health` | — | `{ok, db, version}` |
| GET | `/api/chat/messages?limit=50&before=12` | — | `{messages, hasMore}` |
| POST | `/api/chat/messages` | `{body, country?}` | 201 `{id, body, country, createdAt, mine, system}` |
| GET | `/api/presence` | — | `{countries, total, you}` |
| POST | `/api/presence/ping` | `{country?}` | same as above, sets `tt_sid` cookie |

All state-changing requests are protected by the same-origin CSRF guard. JSON errors use `{"error":{"code","message","field"?}}`.

---

## 7. Architecture

| Layer | Choice |
|-------|--------|
| Language | Rust (stable), Axum + Tokio |
| Database | SQLite (WAL) via `rusqlite` + `r2d2`, blocking calls on `spawn_blocking` |
| Frontend | Vanilla HTML/CSS/JS, embedded with `rust-embed`, no build step |
| Presence | In-memory TTL map behind a `Mutex`, no persistence |
| Transport | gzip/brotli, content-hashed asset URLs, strict CSP, no third-party requests |
| Container | Multi-stage Docker, Debian slim, non-root UID 10001 |

Repository layout:

```
talktalk/
├── Cargo.toml / Cargo.lock
├── Dockerfile / .dockerignore
├── docs/SPEC.md, docs/screenshots/
├── src/
│   ├── main.rs, lib.rs, config.rs, db.rs, web.rs
│   ├── handlers/chat.rs, handlers/public.rs
│   ├── presence.rs, rate_limit.rs, error.rs, models.rs
│   └── auth.rs (token/hash helpers only — no account routes)
├── static/index.html, assets/{app.js,styles.css,glass.js,fonts/}, og.png
├── tests/api.rs
└── .github/workflows/{ci.yml,docker.yml}
```

---

## 8. Design

| Element | Treatment |
|---------|-----------|
| Canvas | Warm white `#f4f1ea`, subtle dot grid, drifting color blobs |
| Type | Geist for UI, Instrument Serif italic for emphasis, Geist Mono for labels |
| Room | One large glass panel: title, message log, connected-country strip, composer |
| Messages | Left for others, solid ink for your own, centered notes for system messages |
| Presence | Live dot + count in the header; flags and counts inside the room |
| Accent | Ember `#ff5a1f` reserved for the mark, live dot, and title dot |

Glass toggle is bound before first paint, persisted as `tt:glass`, and falls back to Lite mode under `prefers-reduced-motion`, Save-Data, or unsupported `backdrop-filter`.

---

## 9. Privacy and security

- No asker/owner identity concept exists. No username, password, email, IP, or user agent is stored.
- The only cookie is a random, HttpOnly `tt_sid` for presence and own-message marking.
- Rate-limit keys are HMAC-hashed; presence keys are hashed before being attached to messages.
- Security headers: CSP (`default-src 'self'`), `nosniff`, `X-Frame-Options: DENY`, `referrer-policy: same-origin`, `Permissions-Policy`, `COOP`, HSTS on HTTPS.
- Cloudflare may inject its own analytics beacon into HTML; the app CSP blocks it, so no third-party script executes.

---

## 10. Performance budget

| Metric | Target |
|--------|--------|
| JS + CSS + fonts transferred | < 180 KB |
| First contentful paint (cable) | ≤ 1.0 s |
| Idle RSS | ≤ 25 MB |
| Docker image | ≤ 100 MB compressed |
| Third-party requests from app code | 0 |

Assets are requested with a content-hash query (`?v=…`) and served with `public, max-age=31536000, immutable`; HTML is `no-cache`.

---

## 11. Deployment

1. Push `main` → CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, Docker smoke test.
2. `docker.yml` publishes `ghcr.io/plusaw/talktalk:latest` and `:sha-<short>`; package is public.
3. Dokploy project **talktalk**, Docker image app, port `3000`, volume `talktalk-data:/data`, health check `GET /api/health`, domain `talk.gigsourcehub.app` with `certificateType=none` behind Cloudflare.
4. Environment: `PUBLIC_URL`, `DATABASE_PATH=/data/talktalk.db`, `PORT=3000`, `TRUST_PROXY=true`.

---

## 12. Testing strategy

- **Rust unit/integration:** validation, country normalization, presence TTL/counts, message pagination, own-message marking, rate limit, security headers, no-account route removal.
- **Browser E2E:** open `/` → chat visible; send from one context → appears in another; country panel updates; glass toggle persists; no horizontal scroll at 320px; no account form anywhere.
- **Live verification:** health 200, two-browser chat + presence, HTTPS, OG tags, zero app-generated third-party requests.

---

## 13. Acceptance criteria

1. No occurrence of “grilled” in product copy, pages, README, or OG image.
2. No username/password field or account route anywhere in the product.
3. `/` opens directly into a usable chat room.
4. The connected-countries panel reflects real sessions and excludes stale ones.
5. Live site passes chat + presence E2E on `https://talk.gigsourcehub.app`.
6. Repo and GHCR package are public; CI green; Dokploy redeploy reproducible.
7. No secrets in repo, image, or client bundle.
