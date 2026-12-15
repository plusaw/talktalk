# talktalk

**Anonymous 1-on-1 chat. Open the link and you're already looking for someone.**

Live: [talk.gigsourcehub.app](https://talk.gigsourcehub.app)

No landing page. No sign-up, username, or password. No stored messages. Two visitors are paired at random, see each other's country, and chat in private. Leave or press **New stranger** and both of you move on.

## Screenshots

| Searching | Connected (desktop) |
| --- | --- |
| ![Searching for a stranger](docs/screenshots/room-searching.png) | ![Connected chat](docs/screenshots/room-desktop.png) |

| Connected (mobile) | Privacy |
| --- | --- |
| ![Chat on mobile](docs/screenshots/room-mobile.png) | ![Privacy page](docs/screenshots/privacy-desktop.png) |

## What it does

- **Random pairs** — the first two people waiting are matched; a third waits their turn.
- **No storage** — messages exist only while the two browsers are connected, in memory.
- **Country, not identity** — a flag and country name are shown; no names, IPs, or accounts.
- **Clean and flat** — solid surfaces, no liquid glass, no decorative effects.
- **One screen** — root loads the chat and starts matching on its own.

## Run locally

```bash
cargo run
# open http://localhost:3000 in two browsers
```

Open two private windows to see the random matching in action. Cloudflare supplies `CF-IPCountry` in production; locally the browser's timezone provides a coarse hint.

Environment: `PORT`, `PUBLIC_URL`, `COOKIE_SECURE`, `RATE_LIMIT_DISABLED`, `TRUST_PROXY`.

## API

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/room?after=<id>` | Enter/poll for a partner and new messages |
| `POST` | `/api/room/message` | Relay `{ body, after, country }` to your partner |
| `POST` | `/api/room/next` | Leave and match with someone new |
| `POST` | `/api/room/leave` | Disconnect beacon |
| `GET` | `/api/health` | Health check |

## Stack

Axum + Tokio (Rust), vanilla JS/CSS, assets embedded with `rust-embed`. No database. Container image built by GitHub Actions and served behind Cloudflare via Dokploy.

See [docs/SPEC.md](docs/SPEC.md) for behavior, privacy, and deployment details.
