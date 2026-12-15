# TalkTalk

**Get grilled. Stay anonymous.**

TalkTalk is a tiny anonymous Q&A app. Claim a page, share one link, and let anyone ask you a question — no account, no name, no trace. You read questions in a private inbox and decide which ones to answer in public.

- **Askers** need zero accounts. Nothing about them is stored — not an email, not a name, not an IP.
- **Owners** get a private inbox, full publishing control, and a public page that looks good in a link preview.
- **The app** is one Rust binary, one SQLite file, no trackers, and zero third-party requests.

Live at **[talk.gigsourcehub.app](https://talk.gigsourcehub.app)**.

---

## What it does

| For askers | For owners |
| --- | --- |
| Ask on any profile page in seconds, no sign-up | Private inbox: pending and published |
| One text box, one button, no identity | Answer (which publishes), or delete anything |
| Honeypot + rate limiting keep spam out | Pause questions whenever you want |
| Clear "no name, no account, no trace" promise | Edit display name, bio, prompt, avatar, accent |

Plus a community **wall** of the latest public answers, link-preview (Open Graph) tags per profile, a sitemap, and a privacy page that states exactly what is stored.

## Liquid glass, optional

The interface is built on a warm-white editorial canvas with oversized black type and Apple-style liquid glass surfaces. Glass is a progressive enhancement: one switch in the header turns every heavy effect off and leaves a crisp, flat, equally complete product.

- Toggle is remembered in `localStorage`.
- `prefers-reduced-motion` turns glass off automatically.
- With glass off: no `backdrop-filter`, no animations, no blurred layers.
- The toggle script runs before first paint, so there is no flash.

## Stack

| Layer | Choice |
| --- | --- |
| Language | Rust (stable), Axum + Tokio |
| Database | SQLite (WAL) via `rusqlite` + `r2d2` |
| Auth | Argon2id passwords, opaque session cookies (hashed in DB) |
| Frontend | Vanilla HTML/CSS/JS, embedded in the binary with `rust-embed` |
| Transport | gzip/brotli compression, security headers, no third-party requests |
| Container | Multi-stage Docker, Debian slim, non-root UID 10001 |

No Node runtime, no build step, no CDN, no analytics.

## Run locally

```bash
cargo run
# → http://127.0.0.1:3000
```

A demo profile is seeded at `/u/demo` on first boot. Data lands in `./data/talktalk.db`.

```bash
cargo test                 # unit + API integration tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Run with Docker

```bash
docker build -t talktalk .
docker run --rm -p 3000:3000 -v talktalk-data:/data talktalk
```

The image is published to **`ghcr.io/plusaw/talktalk:latest`** on every push to `main`.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `PORT` | `3000` | Listen port |
| `DATABASE_PATH` | `./data/talktalk.db` (`/data/talktalk.db` in Docker) | SQLite file; directory is created on boot |
| `PUBLIC_URL` | `https://talk.gigsourcehub.app` | Canonical origin for links, OG tags, sitemap, cookie `Secure` detection |
| `SEED_DEMO` | `true` | Seed the `/u/demo` profile on an empty database |
| `TRUST_PROXY` | `true` | Honour `X-Forwarded-For` / `X-Forwarded-Proto` from a reverse proxy |
| `COOKIE_SECURE` | `auto` | `auto`, `always`, or `never` for the session cookie |
| `RATE_LIMIT_DISABLED` | `false` | Disable rate limiting (local load tests only) |
| `RUST_LOG` | `info,tower_http=warn` | Log filter |

## API

All request and response bodies are JSON. Authenticated routes use the session cookie; state-changing requests require the CSRF token returned by `GET /api/auth/me`.

| Method | Path | Notes |
| --- | --- | --- |
| `GET` | `/api/health` | `{ok, db, version}` |
| `POST` | `/api/auth/register` | `{handle, display_name, password}` → 201 + cookie |
| `POST` | `/api/auth/login` | `{handle, password}` → 200 + cookie |
| `POST` | `/api/auth/logout` | 204, cookie cleared |
| `GET` | `/api/auth/me` | Owner profile + counts, or 401 |
| `PATCH` | `/api/me` | Update profile / pause questions |
| `GET` | `/api/inbox?status=pending\|published\|all` | Private inbox |
| `POST` | `/api/questions/:id/answer` | Answer and publish a question in one step |
| `DELETE` | `/api/questions/:id` | Delete a question |
| `POST` | `/api/profiles/:handle/questions` | Ask anonymously (public, rate limited) |
| `GET` | `/api/profiles/:handle` | Public profile |
| `GET` | `/api/profiles/:handle/answers` | Published Q&As for a profile |
| `GET` | `/api/wall` | Latest public answers |

## Privacy

- No asker identity is collected or stored: no IP, no cookie, no fingerprint, no user agent.
- Rate limiting uses a short-lived in-memory keyed hash, never written to disk.
- Owner passwords are hashed with Argon2id; session tokens are stored only as SHA-256 hashes.
- No third-party scripts, fonts, pixels, or requests of any kind.

## Deployment

The production instance runs on Dokploy as a Docker image app:

- Image `ghcr.io/plusaw/talktalk:latest`, port `3000`
- Volume `talktalk-data:/data`
- Health check `GET /api/health`
- Domain `talk.gigsourcehub.app` behind Cloudflare

The full product and technical specification lives in [`docs/SPEC.md`](docs/SPEC.md).

## License

MIT
