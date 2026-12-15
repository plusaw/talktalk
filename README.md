# talktalk

**No account. No name. Just people.**

talktalk is a tiny anonymous chat room. Open the site and you are already talking — no landing page, no sign-up, no username, no password. Messages are labelled only with the coarse country of the person who sent them, and a live panel shows where everyone connected right now is from.

Live at **[talk.gigsourcehub.app](https://talk.gigsourcehub.app)**.

> The product specification lives in [`docs/SPEC.md`](docs/SPEC.md).

---

## What it does

| You get | You never give |
| --- | --- |
| A chat room on first load | A username or password |
| Anonymous messages with country flags | An email address or name |
| A live “who’s here” panel by country | Your IP address or a browser fingerprint |
| Liquid glass UI with an instant Lite mode | Any account data at all |

One Rust binary, one SQLite file, zero third-party requests from the app.

## Screenshots

| The room | Privacy |
| --- | --- |
| ![Chat room](docs/screenshots/home-desktop.png) | ![Privacy page](docs/screenshots/privacy-desktop.png) |

## Liquid glass, optional

The interface is built on a warm-white editorial canvas with oversized black type and Apple-style liquid glass surfaces. Glass is a progressive enhancement: one switch in the header turns every heavy effect off and leaves a crisp, flat, equally complete product.

- Toggle is remembered in `localStorage` as `tt:glass`.
- `prefers-reduced-motion` and Save-Data turn glass off automatically.
- With glass off: no `backdrop-filter`, no animations, no blurred layers.

## Stack

| Layer | Choice |
| --- | --- |
| Language | Rust (stable), Axum + Tokio |
| Database | SQLite (WAL) via `rusqlite` + `r2d2` |
| Presence | In-memory TTL map, 60-second expiry, no persistence |
| Frontend | Vanilla HTML/CSS/JS, embedded with `rust-embed` |
| Transport | gzip/brotli, content-hashed assets, strict CSP |
| Container | Multi-stage Docker, Debian slim, non-root UID 10001 |

No Node runtime, no build step, no CDN, no analytics.

## Run locally

```bash
cargo run
# → http://127.0.0.1:3000  (you are in the chat already)
```

Data lands in `./data/talktalk.db`. Three welcome messages are added to an empty database.

```bash
cargo test                                  # unit + API integration tests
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
| `PUBLIC_URL` | `https://talk.gigsourcehub.app` | Canonical origin for links, OG tags, sitemap |
| `SEED_DEMO` | `true` | Legacy setting; ignored by the chat build |
| `TRUST_PROXY` | `true` | Honour `X-Forwarded-For` / `X-Forwarded-Proto` and Cloudflare country header |
| `COOKIE_SECURE` | `auto` | `auto`, `always`, or `never` for the `tt_sid` cookie |
| `RATE_LIMIT_DISABLED` | `false` | Disable rate limiting (local load tests only) |
| `RUST_LOG` | `info,tower_http=warn` | Log filter |

## API

| Method | Path | Notes |
| --- | --- | --- |
| `GET` | `/api/health` | `{ok, db, version}` |
| `GET` | `/api/chat/messages?limit=50&before=12` | Recent messages and a `hasMore` flag |
| `POST` | `/api/chat/messages` | `{body, country?}` → 201 message; 12/min limit |
| `GET` | `/api/presence` | Countries of currently connected people |
| `POST` | `/api/presence/ping` | `{country?}` → refreshes presence, sets `tt_sid` cookie |

There are no account endpoints. Every state-changing route is same-origin only.

## Privacy

- No name, username, password, email, IP address, or fingerprint is collected.
- Presence is a short-lived in-memory map keyed by a random session id; it expires after 60 seconds.
- The country code comes from Cloudflare’s header when available, otherwise from a coarse browser hint; only the two-letter code is kept.
- Messages are public to everyone in the room. Don’t share anything you would not want a stranger to read.
- No third-party scripts, fonts, pixels, or requests of any kind from the app.

## Deployment

Production runs on Dokploy as a Docker image app:

- Image `ghcr.io/plusaw/talktalk:latest`, port `3000`
- Volume `talktalk-data:/data`
- Health check `GET /api/health`
- Domain `talk.gigsourcehub.app` behind Cloudflare

## License

MIT
