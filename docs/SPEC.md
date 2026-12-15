# TalkTalk — Product & Technical Specification

**Version:** 1.0 (MVP)
**Status:** Approved for build
**Product:** TalkTalk — anonymous questions, public answers.
**Live URL:** <https://talk.gigsourcehub.app>
**Repository:** <https://github.com/plusaw/talktalk>
**Container image:** `ghcr.io/plusaw/talktalk`

---

## 1. Summary

TalkTalk is a lightweight anonymous Q&A app. Anyone can claim a page, share one link, and receive questions from people who do not need an account and never have to give a name. The owner reads questions in a private inbox and chooses which ones to answer publicly on their page and on the community wall.

The product promise is simple:

> **Get grilled. Stay anonymous.**

- **Askers** need zero accounts and leave zero stored identity.
- **Owners** get a private inbox, full publishing control, and a shareable public page.
- **The app** stays small, fast, and private: one Rust binary, one SQLite file, no trackers, no third-party requests.

The visual direction is an editorial, warm-white canvas with oversized black typography and Apple-style **liquid glass** surfaces. Glass is a progressive enhancement: one switch turns every heavy effect off and leaves a crisp, flat, equally complete product.

---

## 2. Goals and non-goals

### 2.1 Goals

| # | Goal | Success signal |
|---|------|----------------|
| G1 | Ask a question without friction | A visitor can send a question on a profile page in under 15 seconds, with no account |
| G2 | Give owners control | Owner can publish, answer, delete, pause questions, and edit their page |
| G3 | Make sharing natural | Public page is link-preview friendly and has one-tap copy/share |
| G4 | Protect asker privacy | No asker identity, account, email, or IP address is stored in the database |
| G5 | Stay lightweight | Single container < 100 MB image, < 25 MB RSS idle, JS + CSS + fonts < 180 KB over the wire |
| G6 | Make glass optional | Toggle switches to a flat "Lite" mode with zero backdrop filters and zero animations; choice persists |
| G7 | Ship repeatably | One Docker image, one SQLite volume, health endpoint, documented env vars |

### 2.2 Non-goals (v1)

- Real-time chat, DMs, or image/voice messages.
- Email collection, password recovery by email, magic links, or OAuth.
- Native mobile apps.
- Public user directory, follower graph, likes, or notifications.
- Rich text or Markdown rendering (all user text is plain text).
- Multi-language UI (English only in v1; copy is kept short and simple).
- Per-asker threaded follow-ups.
- Built-in AI moderation.

---

## 3. Brand and voice

- **Name:** TalkTalk. Wordmark set in tight lowercase: `talktalk` with a small ember dot or flame mark.
- **Headline:** "Get grilled."
- **Subline:** "Anonymous questions. Public answers. Zero clout."
- **Voice:** dry, warm, concise, never corporate. Labels are lowercase or sentence case; no exclamation marks in UI chrome.
- **Palette:** warm paper `#f4f1ea`, ink `#12110f`, ember `#ff5a1f`, butter `#ffd76a`, moss `#2f6b4f`, plus soft pastel glass tints.
- **Type:** self-hosted variable grotesk (Geist) + monospace (Geist Mono) for labels and metadata, with an italic serif accent (Instrument Serif) for one editorial word per hero. System-font fallback only if fonts fail.

---

## 4. Users and core loop

### 4.1 Personas

| Persona | Needs | Account? |
|---------|-------|----------|
| **Asker** (visitor) | Ask something honest without revealing identity; see whether it was answered | No |
| **Owner** (creator) | A page that feels like theirs, a private inbox, control over what goes public | Yes (handle + password) |
| **Reader** (visitor) | Browse the public wall and discover interesting answers | No |

### 4.2 Core loop

1. Owner claims a handle at `/join` (handle, display name, password).
2. Owner shares `talk.gigsourcehub.app/u/<handle>`.
3. Asker opens the link, types a question, presses **Send it**. No account, no name.
4. Question lands in the owner's private inbox as **pending**.
5. Owner answers in their own words (or deletes it). Answering publishes the Q&A atomically.
6. The answered Q&A appears on the owner's public page and on the public **Wall**.

### 4.3 Seed content

On first boot (empty database, `SEED_DEMO=true`) the app seeds one read-only-style demo owner:

- Handle: `demo` (reserved), display name "Mira", bio and prompt written as an example page, 4 published Q&As.
- The demo page is labelled **Demo page** and cannot be logged into. Its password hash is an unguessable random value discarded at seed time.
- Visitors may ask the demo questions; they land in a demo inbox nobody can open. To avoid a silent black hole, the demo page shows a notice that it is an example and points to **Claim your page**. Questions sent to demo are still rate-limited and stored only if they pass validation. (Implementation may instead reject demo submissions with a friendly nudge; either behavior is acceptable if the notice is present. Chosen behavior: accept, store, never publish.)

---

## 5. Functional requirements

### 5.1 Accounts and sessions

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-A1 | Claim a page with handle, display name, password | `POST /api/auth/register` creates user and signs them in |
| FR-A2 | Handle rules | 3–20 chars, `[a-z0-9_]`, starts with a letter, case-insensitive, unique, not reserved |
| FR-A3 | Reserved handles | `admin, api, login, join, inbox, settings, wall, u, demo, privacy, about, help, support, talktalk, root, null, undefined` |
| FR-A4 | Password rules | 8–128 characters; hashed with Argon2id (unique salt); never logged |
| FR-A5 | Sign in / sign out | `POST /api/auth/login`, `POST /api/auth/logout`; generic failure message |
| FR-A6 | Session | 256-bit random token in `HttpOnly; SameSite=Lax; Path=/` cookie; only SHA-256 hash stored; 30-day expiry; `Secure` when request is HTTPS |
| FR-A7 | Current session | `GET /api/auth/me` returns owner profile, pending count, published count or 401 |
| FR-A8 | No recovery in v1 | UI states clearly: "No email, no reset — choose a password you'll remember." |

### 5.2 Owner profile and settings

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-P1 | Edit page | Display name (1–40), bio (0–160), prompt (1–120), avatar emoji (one of 12 presets), accent (one of 6 tokens) |
| FR-P2 | Pause questions | `accepting` boolean; when false, public page hides the ask form and API rejects new questions with 403 |
| FR-P3 | Share | Copy link button + native share sheet when available |
| FR-P4 | Preview | Owner can open their public page from the inbox |

### 5.3 Anonymous questions

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-Q1 | Ask anonymously | `POST /api/profiles/:handle/questions` accepts `{body, website?}`; no auth |
| FR-Q2 | Validation | Body trimmed, control chars stripped (except newline/tab), 2–280 Unicode chars, max 6 lines, max 2 URLs |
| FR-Q3 | Honeypot | Hidden `website` field must be empty; if filled, return 200 `{ok:true}` and store nothing |
| FR-Q4 | Rate limits | Per asker key: 5 questions / 10 min and 20 / day; per target: 60 / hour; per IP: 30 / hour. Exceeded → 429 with friendly message and `Retry-After` |
| FR-Q5 | Privacy | No IP, user agent, cookie, or asker-supplied identity stored with a question |
| FR-Q6 | Target checks | 404 unknown handle, 403 if not accepting, 429 if limited, 503 if DB error |

### 5.4 Inbox and publishing

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-I1 | Inbox list | Auth required; returns own questions filtered by `pending`, `published`, or `all`, newest first |
| FR-I2 | Answer and publish | `POST /api/questions/:id/answer` `{body}` (1–600 chars); only own question; sets `answered`, stores answer and timestamp; one transaction |
| FR-I3 | Delete | `DELETE /api/questions/:id`; only own question; removes from public page/wall immediately |
| FR-I4 | Counts | Pending and published counts update in UI without full page reload |
| FR-I5 | Ownership isolation | Any other user's question id returns 404 (not 403) to avoid leaking existence |

### 5.5 Public page, wall, and sharing

| ID | Requirement | Acceptance |
|----|-------------|------------|
| FR-PUB1 | Public profile | `GET /api/profiles/:handle` returns display name, handle, bio, prompt, avatar, accent, accepting flag, published count, published Q&As newest first |
| FR-PUB2 | Pagination | Cursor-based (`?before=<unix_ms>&limit=20`), max 50 |
| FR-PUB3 | Public wall | `GET /api/wall?limit=12&before=...` returns latest published Q&As across all owners with profile summary |
| FR-PUB4 | Link previews | Server injects per-profile `<title>`, description, canonical URL, and Open Graph/Twitter tags into the HTML shell for `/u/:handle` |
| FR-PUB5 | Static OG image | `/og.png` 1200×630 social card |
| FR-PUB6 | SEO | `robots.txt` allows public pages, disallows `/inbox`; `sitemap.xml` optional |

### 5.6 Pages (SPA routes)

| Route | View | Auth |
|-------|------|------|
| `/` | Landing: hero, live demo Q&A, how it works, wall preview, CTA | Public |
| `/u/:handle` | Public page with ask box and published answers | Public |
| `/wall` | Latest published answers across TalkTalk | Public |
| `/join` | Claim a page | Public (redirects to `/inbox` if signed in) |
| `/login` | Sign in | Public |
| `/inbox` | Owner dashboard: pending, published, settings | Owner (redirects to `/login?next=/inbox`) |
| `/privacy` | Plain-language privacy explainer | Public |
| `*` | Friendly 404 with links home | Public |

### 5.7 Error and empty states

- Empty inbox: "Nothing to grill yet. Share your link and watch the questions roll in." + copy link.
- Empty public page: friendly prompt and the ask box.
- Empty wall: demo answers fill the space until real answers exist.
- Offline/API failure: inline error with retry, never a blank screen.
- Form errors: specific, near the field, with `aria-live` announcements.

---

## 6. UI and liquid glass design

### 6.1 Art direction

Inspired by the restraint of the reference site (<https://liquidglass.onemorethink.dev/>) and Apple's liquid glass materials, implemented from scratch in CSS — no reference code, WebGL, or third-party UI library.

- Warm paper canvas with a faint dotted grid and thin editorial frame lines with small circular registration marks (hidden on small screens).
- Oversized, tightly tracked grotesk headline; italic serif accent on one word; mono labels such as `Fig. 01 — claim`.
- Surfaces are translucent glass pills and cards: saturated backdrop blur, bright 1px specular rim, soft inner highlight, subtle outer shadow.
- Behind the glass, three large soft color blobs (ember, butter, moss/blue) drift slowly, so blur and refraction have something to reveal.
- Buttons: primary is solid ink pill with white text; secondary is glass pill. Accent ember is reserved for the mark, links, focus ring, and small highlights.
- No stock photos, no illustration library. Profile avatars are emoji on a tinted glass squircle.

### 6.2 Glass implementation (no WebGL)

| Layer | Technique | Cost control |
|-------|-----------|--------------|
| Background blobs | 3 absolutely positioned radial gradients, animated with `transform` only | Paused when off-screen (`animation-play-state` via `IntersectionObserver` not required; fixed layer is always visible, but hidden in Lite) |
| Glass surface | `background: linear-gradient(...)`, `backdrop-filter: blur(22px) saturate(180%)`, `-webkit-backdrop-filter`, inset highlights | One backdrop-filter per surface; never nested |
| Specular sheen | `::before` gradient following pointer via `--mx/--my` custom properties | Pointer handler only when glass is on, rAF-throttled, disabled on touch and reduced-motion |
| Hero lens | Decorative glass disc with stronger blur and rim light, CSS only | Hidden in Lite |
| Ticker/marquee | Mono text strip, `transform` animation | Paused in Lite; static in reduced motion |

No canvas, no WebGL, no JS animation loop, no scroll-linked effects, no external fonts/CDNs at runtime.

### 6.3 Glass toggle and automatic fallback

- A labelled switch **Liquid glass** is always reachable in the top navigation (and in inbox settings on mobile).
- States: `on` (default when capable) and `off` → `<html data-glass="off">`.
- Persisted in `localStorage` key `tt:glass` (`"on"` / `"off"`). Default follows capability.
- **Automatic Lite fallback** when any of these is true (unless the user explicitly turned glass on? No — safety wins):
  - `prefers-reduced-motion: reduce` → default off, motion disabled regardless.
  - `navigator.connection.saveData` → default off.
  - `navigator.deviceMemory && < 2` or `hardwareConcurrency && <= 2` → default off.
  - Browser lacks `backdrop-filter` support → off and switch disabled with explanation.
- The toggle updates `aria-checked`, label text ("On"/"Off"), and fires a polite live-region message ("Liquid glass off — lite mode").
- **Lite mode guarantees:** `backdrop-filter: none`, `animation: none`, `transition: none` on decorative elements, no pointer sheen, no blobs, solid paper background, cards become 1px-bordered solid white/cream surfaces. Every feature and piece of information remains identical.
- Reduced motion in Glass mode: blobs and ticker stop, transitions reduced to near-zero, sheen disabled.

### 6.4 Accessibility

- Landmarks (`header`, `nav`, `main`, `footer`), one `h1` per view, logical heading order.
- Visible `:focus-visible` ring (2px ink + offset; ember on dark) on every interactive element.
- All controls keyboard operable; mobile nav and tabs use real buttons and `aria-selected`/`aria-controls`.
- Color contrast ≥ 4.5:1 for body text and ≥ 3:1 for large text in both modes; placeholder text meets contrast.
- Form fields have labels (visually hidden where design uses placeholders), error text linked with `aria-describedby`, toasts use `role="status"`.
- Touch targets ≥ 44px on mobile.
- Content is usable at 200% zoom and 320px width.

### 6.5 Responsive behavior

- Breakpoints: 1024px, 760px, 480px.
- Landing: desktop 12-col editorial grid; mobile stacks hero, demo card, steps.
- Profile: desktop two columns (sticky ask panel left, answers right); mobile ask panel first, collapsible sticky bar not required.
- Inbox: desktop sidebar + content; mobile top segmented tabs.
- No horizontal overflow at 320px.

### 6.6 Motion

- Durations 180–380ms, easing `cubic-bezier(.2,.8,.2,1)`.
- Page enter: 12px fade-up, staggered ≤ 60ms per item, capped at 5 items.
- View Transitions API used only if available and motion is allowed; otherwise instant.
- Nothing flashes more than 3 times per second.

---

## 7. Architecture

### 7.1 Stack

| Layer | Choice | Why |
|-------|--------|-----|
| Language | Rust (stable) | Small static binary, memory safety, predictable performance |
| HTTP | Axum + Tokio | Mature, minimal, tower ecosystem |
| Templates/UI | Vanilla HTML/CSS/ES modules, embedded in binary | No Node runtime, no build step, tiny payload |
| Database | SQLite (WAL) via rusqlite + r2d2 pool, blocking calls on `spawn_blocking` | Single file, zero-ops, easy Dokploy volume |
| Auth | Argon2id + opaque session cookies | No JWT footguns, instant revocation |
| Assets | `rust-embed`, gzip/brotli via `tower-http` | One artifact, cache-friendly |
| Container | Multi-stage Docker, Debian slim runtime, non-root | Reproducible, small |
| Registry | GHCR (`ghcr.io/plusaw/talktalk`) | Built by GitHub Actions and/or local buildx |
| Hosting | Dokploy (Docker image app) | Requested |

### 7.2 Runtime topology

```
Browser ──HTTPS──▶ Cloudflare ──HTTPS──▶ Traefik (Dokploy) ──HTTP──▶ talktalk:3000
                                                                       │
                                                            /data/talktalk.db (volume)
```

One process, one container, one volume. No Redis, no cron, no sidecars.

### 7.3 Repository layout

```
talktalk/
├── Cargo.toml / Cargo.lock
├── Dockerfile / .dockerignore
├── docs/SPEC.md
├── src/
│   ├── main.rs        # bootstrap, config, graceful shutdown, healthcheck mode
│   ├── lib.rs         # router assembly
│   ├── config.rs
│   ├── db.rs          # pool, migrations, queries, demo seed
│   ├── models.rs      # DTOs and validation
│   ├── auth.rs        # password hashing, sessions, extractors
│   ├── rate_limit.rs  # in-memory fixed-window limiter with hashed keys
│   ├── handlers/      # auth, profiles, questions, inbox, wall
│   └── web.rs         # static assets, SPA fallback, OG injection, headers
├── static/
│   ├── index.html, app.js, styles.css, glass.js
│   ├── fonts/, og.png, favicon.svg, robots.txt
├── tests/api.rs
└── .github/workflows/ci.yml, docker.yml
```

### 7.4 Data model

```sql
users (
  id            TEXT PRIMARY KEY,          -- 16 random bytes hex
  handle        TEXT NOT NULL UNIQUE COLLATE NOCASE,
  display_name  TEXT NOT NULL,
  bio           TEXT NOT NULL DEFAULT '',
  prompt        TEXT NOT NULL DEFAULT 'Ask me anything. I can take it.',
  avatar        TEXT NOT NULL DEFAULT '🔥',
  accent        TEXT NOT NULL DEFAULT 'ember',
  password_hash TEXT NOT NULL,
  accepting     INTEGER NOT NULL DEFAULT 1,
  created_at    INTEGER NOT NULL           -- unix ms
);

sessions (
  token_hash TEXT PRIMARY KEY,             -- sha256(token) hex
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);

questions (
  id          TEXT PRIMARY KEY,            -- 16 random bytes hex
  user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  body        TEXT NOT NULL,
  answer      TEXT,                        -- NULL while pending
  status      TEXT NOT NULL CHECK (status IN ('pending','answered')),
  created_at  INTEGER NOT NULL,
  answered_at INTEGER
);

INDEX questions(user_id, status, created_at DESC);
INDEX questions(status, answered_at DESC);   -- wall feed
INDEX sessions(expires_at);
```

- SQLite pragmas: `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000`, `synchronous=NORMAL`.
- Schema version tracked with `PRAGMA user_version`; migrations are idempotent SQL steps applied at boot.
- No `asker_ip`, no `email`, no `user_agent` columns anywhere.

### 7.5 Configuration

| Env var | Default | Notes |
|---------|---------|-------|
| `PORT` | `3000` | Listen port |
| `DATABASE_PATH` | `/data/talktalk.db` in Docker, `./data/talktalk.db` locally | SQLite file; directory auto-created |
| `PUBLIC_URL` | `https://talk.gigsourcehub.app` | Used for canonical/OG URLs and share hints |
| `SEED_DEMO` | `true` | Seeds `@demo` when DB has no users |
| `TRUST_PROXY` | `true` | Trust `X-Forwarded-For` / `X-Forwarded-Proto` from Dokploy's Traefik |
| `COOKIE_SECURE` | `auto` | `auto` = Secure when forwarded proto is https |
| `RATE_LIMIT_DISABLED` | `false` | Test-only escape hatch; never set in production |
| `RUST_LOG` | `info,tower_http=info` | Logs never include question/answer bodies or IPs |

---

## 8. API contract

All endpoints are JSON under `/api`. Errors use `{"error":{"code":"...","message":"..."}}` with appropriate HTTP status. Validation errors include `field`.

### 8.1 Auth

| Method | Path | Body | Result |
|--------|------|------|--------|
| POST | `/api/auth/register` | `{handle, display_name, password}` | 201 `{user, pending, published}` + cookie |
| POST | `/api/auth/login` | `{handle, password}` | 200 `{user, pending, published}` + cookie |
| POST | `/api/auth/logout` | — | 204, cookie cleared |
| GET | `/api/auth/me` | — | 200 `{user, pending, published}` or 401 |

### 8.2 Owner

| Method | Path | Body | Result |
|--------|------|------|--------|
| PATCH | `/api/me` | any of `{display_name, bio, prompt, avatar, accent, accepting}` | 200 `{user}` |
| GET | `/api/inbox?status=pending\|published\|all` | — | 200 `{items:[{id, body, answer, status, created_at, answered_at}], pending, published}` |
| POST | `/api/questions/:id/answer` | `{body}` | 200 `{item}` |
| DELETE | `/api/questions/:id` | — | 204 |

### 8.3 Public

| Method | Path | Body | Result |
|--------|------|------|--------|
| GET | `/api/profiles/:handle` | — | 200 `{profile, answers, next_cursor}` or 404 |
| GET | `/api/profiles/:handle/answers?before=&limit=` | — | 200 `{answers, next_cursor}` |
| POST | `/api/profiles/:handle/questions` | `{body, website?}` | 201 `{ok:true}` |
| GET | `/api/wall?before=&limit=` | — | 200 `{items:[{id, body, answer, answered_at, profile:{handle, display_name, avatar, accent}}], next_cursor}` |
| GET | `/api/health` | — | 200 `{ok:true, version, db:"ok"}` |

### 8.4 Shapes

```json
// User (private)
{"id":"…","handle":"mira","display_name":"Mira Chen","bio":"…","prompt":"…","avatar":"🔥","accent":"ember","accepting":true,"created_at":1760000000000}

// Public profile (no id, no created_at)
{"handle":"mira","display_name":"Mira Chen","bio":"…","prompt":"…","avatar":"🔥","accent":"ember","accepting":true,"published":12}

// Answer item (public)
{"id":"…","body":"…","answer":"…","answered_at":1760000000000,"profile":{"handle":"mira","display_name":"Mira Chen","avatar":"🔥","accent":"ember"}}
```

Pending questions never include `answer` in public endpoints; pending items only appear in the authenticated inbox.

---

## 9. Security, privacy, and abuse controls

### 9.1 Privacy commitments

- No email, phone, real name, or birthdate collected. Handle and password only.
- Anonymous questions store only the question text and timestamp. No IP, no user agent, no cookies, no fingerprint.
- Rate limiting uses `HMAC-SHA256(server_random_key, client_ip || window_start)` held only in memory; keys rotate every window and vanish on restart.
- Server logs omit query strings, cookies, request bodies, and client IPs. Access log fields: method, path template, status, duration.
- No analytics, pixels, CDNs, or external font requests. `Referrer-Policy: same-origin`; outbound links (if any) use `rel="noopener noreferrer"`.
- Database contains no third-party tracking identifiers.

### 9.2 Authentication and authorization

- Argon2id (default params: m=19456 KiB, t=2, p=1) with 16-byte random salt.
- Login runs a dummy Argon2 verify for unknown handles to reduce timing-based enumeration; error is always "Wrong handle or password."
- Session tokens: 32 random bytes, base64url; cookie `tt_session`, `HttpOnly`, `SameSite=Lax`, `Path=/`, `Max-Age=30d`, `Secure` on HTTPS. Stored as SHA-256 hex. Logout deletes row and clears cookie. Expired sessions rejected and lazily deleted.
- Every owner query is scoped by `user_id = session.user_id`.
- Registration conflict returns 409 "That handle is taken." (acceptable; handles are public).
- Owner mutations reject cross-site origins: if `Origin` is present it must match the request host; `Sec-Fetch-Site` must be `same-origin` or `none` when present.

### 9.3 Input handling and XSS

- All user content rendered with `textContent` / DOM builders, never interpolated into `innerHTML`.
- HTML shell OG injection escapes `& < > " '`.
- JSON body limit 16 KB; request timeout 15 s; max answer 600 chars; max question 280 chars.
- Control characters stripped; Unicode normalized to NFC; whitespace collapsed; zero-width chars removed.
- URLs in questions/answers are never auto-linked.

### 9.4 Abuse controls

- Honeypot field `website` on the ask form (visually hidden, `tabindex="-1"`, `autocomplete="off"`).
- Fixed-window rate limits (see FR-Q4); in-memory, bounded to 50k entries with periodic sweep.
- Per-target limit protects a single owner from floods; global IP limit protects the service.
- Content limits (length, lines, links) reject link-spam and wall-of-text.
- Owners can delete any item instantly and pause questions; demo profile is clearly labelled.

### 9.5 HTTP security headers

```
Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: same-origin
Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=(), usb=()
Cross-Origin-Opener-Policy: same-origin
Strict-Transport-Security: max-age=31536000; includeSubDomains   (only when HTTPS)
```

`style-src 'unsafe-inline'` is required only for dynamic CSS custom properties (accent color, sheen position); no inline scripts exist.

### 9.6 Known limitations (documented, accepted for v1)

- No password recovery (no email collected). Mitigation: clear copy at signup; owner can change password while signed in (not in v1 UI) — future work.
- Cloudflare/Traefik infrastructure logs may transiently contain IP addresses; the application does not.
- In-memory rate limits reset on restart and are per-instance (single instance deployment).
- No global report queue; owners moderate their own pages. Hosting provider abuse handling is out of band.

---

## 10. Performance budgets

| Budget | Target | Measurement |
|--------|--------|-------------|
| HTML + CSS + JS (gzip) | ≤ 45 KB | `curl --compressed -w '%{size_download}'` |
| Fonts | ≤ 110 KB total (2–3 woff2) | file sizes |
| First contentful paint (cable) | ≤ 1.0 s | Playwright trace / local throttle |
| API p95 (local, 100 concurrent reads) | ≤ 20 ms | smoke benchmark |
| Idle RSS | ≤ 25 MB | container stats |
| Docker image | ≤ 100 MB compressed | `docker images` |
| Third-party requests | 0 | Playwright network log |
| Lite mode animations | 0 | computed style audit |

Implementation rules: static assets served with `Cache-Control: public, max-age=3600` for fonts/img and `no-cache` for HTML/JS/CSS (or hashed query `?v=`); compression enabled; no render-blocking JS (`type="module"` with `defer` semantics); fonts `font-display: swap` with `preload` for the primary face.

---

## 11. Deployment

### 11.1 Pipeline

1. Source pushed to `plusaw/talktalk` (`main`).
2. GitHub Actions `ci.yml`: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, Docker build (no push) on PR/main.
3. GitHub Actions `docker.yml` (or local buildx if Actions minutes/registry permissions block): build and push `ghcr.io/plusaw/talktalk:latest` and `:sha-<short>`; package visibility public; OCI labels link to repo.
4. Dokploy project **talktalk**, application **talktalk**, source = Docker image `ghcr.io/plusaw/talktalk:latest`, port `3000`, volume `talktalk-data:/data`, health check `/api/health`.
5. Domain `talk.gigsourcehub.app` (HTTPS, Cloudflare proxied, origin cert type `none` consistent with other apps on this Dokploy instance). If Dokploy auto-cert fails behind Cloudflare, use `certificateType=none` as existing apps do.
6. Verify live: health 200, register/ask/answer flow works on the public URL, assets cached, security headers present, OG tags correct.

### 11.2 Docker

- Build stage: `rust:1-bookworm` (or pin current stable), `cargo build --release --locked`.
- Runtime: `debian:bookworm-slim`, `ca-certificates`, non-root user `app` (UID 10001), binary at `/usr/local/bin/talktalk`, `VOLUME /data`, `EXPOSE 3000`.
- `HEALTHCHECK CMD ["/usr/local/bin/talktalk","healthcheck"]` — binary performs a minimal HTTP GET to localhost, no curl needed.
- `.dockerignore`: `target`, `.git`, `data`, `docs` screenshots, etc.
- Build for `linux/amd64` (server architecture); optionally `linux/arm64`.

### 11.3 Operations

- Backups: SQLite file is the only state; volume snapshot/copy is sufficient. WAL checkpoint on graceful shutdown.
- Upgrade: Dokploy pull latest image + redeploy; migrations run at boot.
- Rollback: redeploy previous `sha-` tag.
- Logs: stdout/stderr JSON-ish text, no PII.

---

## 12. Testing strategy

- **Unit (Rust):** validation functions, handle rules, body cleaning, rate limiter windows, HTML escaping.
- **Integration (Rust, `tests/api.rs`):** spin up router against a temp SQLite file and exercise:
  - register → me → logout → login; duplicate handle; bad password; reserved handle
  - ask anonymously → pending in owner inbox → answer → public profile + wall; delete removes it
  - second user cannot answer/delete first user's question (404)
  - paused profile rejects asks; honeypot silently drops; over-length rejected; rate limit 429
  - OG injection escapes hostile display names
- **Browser E2E (Playwright, local + live):**
  - Owner claims page; second browser context asks; owner answers; answer visible publicly.
  - Glass toggle: on → off changes computed styles (`backdrop-filter: none`, `animation-name: none`), persists across reload; auto-fallback under `prefers-reduced-motion`.
  - Mobile 390×844 and desktop 1440×1000 screenshots; no horizontal scroll at 320px.
  - No console errors beyond the expected `401` from `GET /api/auth/me` when signed out; zero third-party requests.
- **Performance smoke:** transfer sizes, container memory, image size.

---

## 13. Acceptance criteria (definition of done)

1. Spec committed to `docs/SPEC.md` before application code.
2. `https://talk.gigsourcehub.app` serves the app over HTTPS with valid certificate.
3. A new owner can claim a page, share the link, receive an anonymous question, answer it, and see it on their public page and the wall — verified end-to-end on the live URL.
4. Glass mode shows the full liquid-glass aesthetic; the toggle turns it off, persists, and Lite mode has no blur/animation and remains fully usable.
5. Landing, profile, auth, inbox, wall, privacy, and 404 pages are responsive and match the design language.
6. Security headers, HttpOnly session cookie, Argon2id hashes, rate limits, and no stored asker identity are verified by tests/manual checks.
7. Repo `plusaw/talktalk` is public with README, spec, screenshots, and CI; image `ghcr.io/plusaw/talktalk` is public and deployable.
8. Dokploy app runs with persistent volume and passes `/api/health`; redeploy is reproducible from the image.
9. No secrets (GitHub token, Dokploy password) exist in the repo, image, or client bundle.

---

## 14. Milestones

| Milestone | Deliverable |
|-----------|-------------|
| M0 Spec | This document, committed and pushed |
| M1 Backend | Axum API + SQLite + tests green |
| M2 Frontend | All views, glass + lite, responsive |
| M3 QA | Rust + Playwright tests, screenshots, perf checks |
| M4 Release | Public repo, GHCR image, Dokploy live URL verified |

## 15. Future ideas (not v1)

Recovery codes, password change, per-asker anonymous threads, share cards per answer, custom themes, export/delete account, report queue, Redis-backed rate limits for multi-instance, RSS feed for public pages.
