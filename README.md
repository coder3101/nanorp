<div align="center">

<img src="assets/nanorp.png" alt="NanoRP" width="140" />

# NanoRP

**A lightweight, self-hosted AI roleplay chat — installable as a PWA.**

Bring your own characters, props, and models. Single Rust binary, embedded SQLite, zero JS runtime.

[![CI](https://github.com/coder3101/nanorp/actions/workflows/ci.yml/badge.svg)](https://github.com/coder3101/nanorp/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/coder3101/nanorp?logo=github&color=22b8cf)](https://github.com/coder3101/nanorp/releases)
[![Container](https://img.shields.io/badge/ghcr.io-coder3101%2Fnanorp-2496ED?logo=docker&logoColor=white)](https://github.com/coder3101/nanorp/pkgs/container/nanorp)
[![License: MIT](https://img.shields.io/badge/license-MIT-brightgreen)](LICENSE)

</div>

https://github.com/user-attachments/assets/5b9d48af-aff3-41fa-b20f-04613df05a29

## Why NanoRP?

One static Rust binary ([Axum](https://github.com/tokio-rs/axum) + [Leptos](https://leptos.dev) WASM) and one embedded SQLite file — no Node, Python, Postgres, or Redis. Runs comfortably on a Raspberry Pi, small VPS, or laptop so your GPU stays focused on inference.

## Quick start

```bash
docker run -d --name nanorp \
  -p 3000:3000 \
  -v nanorp-data:/data \
  ghcr.io/coder3101/nanorp:latest
```

Or with Docker Compose (`docker compose up -d`), then open <http://localhost:3000>. Images ship for `linux/amd64` and `linux/arm64`.

> **Single-user app:** NanoRP has no built-in auth. Run it on a trusted network or behind an authenticating reverse proxy.
>
> **Ollama on host:** Use `http://host.docker.internal:11434` (on Linux, pass `--add-host=host.docker.internal:host-gateway`).
>
> **Backups & permissions:** All state (`nanorp.db`, `avatars/`, `attachments/`, and `secret.key`) lives in `/data`. Stop the container before backing up so SQLite + WAL stay consistent. The container runs as uid `10001` (`chown -R 10001` if bind-mounting a host directory).

### First steps

1. **Settings → Providers** — add [Ollama](https://ollama.com) (URL only) or any OpenAI-compatible API (URL + key).
2. **Characters** — create one manually or generate one from a short description.
3. **Chat** — pick a model, optionally enable **Props** in the header for interactive visual cards/HUDs, and start talking (or install NanoRP to your home screen as a PWA).

## Features

- **Characters:** Custom name, role, personality, system prompt (`{{char}}` / `{{user}}`), greeting, avatar, AI character generation, duplicate/search, and JSON import/export.
- **Props (Visual Tool Calling):** Optional per-chat native tool calling (OpenAI-compatible & Ollama) that renders interactive cards, a collapsible single-line live Scene & HUD bar, full-screen visual/haptic effects, and sandboxed SVG-to-canvas drawings right inside the chat. Ships with 7 built-in Props — **Scene Banner**, server-side **Dice Roll** (real RNG with DC & nat 20/1), **Status & HUD** meters, clickable **Story Choices**, **In-World Artifacts** (letters, CRT terminals, dossiers, items), **Stage Effects** (confetti, floating hearts, bloodbath, screen shake, lightning flash, sparks, snow, rain, and mobile vibration), and **Canvas Sketch** (model-drawn animated SVG rendered like a crisp vector GIF with pause/play, lightbox, and PNG export) — plus a `/props` custom builder with live preview, AI generation, and JSON import/export. Models without tool support are detected automatically with one-click **Disable Props & Retry**.
- **Models & Privacy:** Multiple Ollama and OpenAI-compatible providers, mid-chat model switching, manual model IDs, sampling controls (temperature, top-p, max tokens), and ChaCha20-Poly1305 encrypted API keys at rest. No telemetry or accounts.
- **Resilient Chat:** Token-by-token streaming with instant stop, automatic live re-attach after page refresh or mobile PWA backgrounding, non-intrusive auto-scroll, collapsible reasoning (`<think>`) blocks, inline message editing + regeneration, drag-and-drop/paste image uploads (up to 5 per turn), Markdown + copy, rename, and Markdown/JSON export.
- **PWA & UI:** Installable Progressive Web App with offline fallback, light/dark themes with no flash on paint, mobile bottom-sheet dialogs, safe-area support, and accessible keyboard navigation.

## Configuration

| Variable           | Default        | Description                         |
| ------------------ | -------------- | ----------------------------------- |
| `LEPTOS_SITE_ADDR` | `0.0.0.0:3000` | Server bind address                 |
| `XDG_CONFIG_HOME`  | `/data`        | Directory for SQLite DB and uploads |
| `RUST_LOG`         | `info`         | Log level (`error`/`warn`/`info`/…) |

## Development

Requires Rust, `wasm32-unknown-unknown`, and [`cargo-leptos`](https://github.com/leptos-rs/cargo-leptos):

```bash
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked

cargo leptos watch            # dev server at http://127.0.0.1:3000
cargo leptos build --release  # production build in target/
```

CI checks:

```bash
cargo fmt --all --check
cargo test --features ssr --no-default-features
cargo clippy --all-targets --features ssr --no-default-features -- -D warnings
cargo clippy --lib --target wasm32-unknown-unknown --features hydrate --no-default-features -- -D warnings
```

In development, data is stored in `~/.config/nanorp/` (macOS: `~/Library/Application Support/nanorp/`).

## License

[MIT](LICENSE) © coder3101
