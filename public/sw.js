// NanoRP Service Worker — enables PWA installability, fast static asset loads,
// and a clean offline notice without ever interfering with live /api streams.

const CACHE_NAME = "nanorp-static-v2";
const PRECACHE_URLS = [
  "/manifest.webmanifest",
  "/favicon.ico",
  "/logo.png",
  "/mark.png",
  "/icon-192.png",
  "/icon-512.png",
  "/apple-touch-icon.png",
];

const OFFLINE_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <title>NanoRP — Offline</title>
  <style>
    :root { color-scheme: dark light; }
    body {
      margin: 0;
      min-height: 100dvh;
      display: grid;
      place-items: center;
      padding: 1.5rem;
      font-family: system-ui, -apple-system, sans-serif;
      background: #0b101b;
      color: #f1f5f9;
      text-align: center;
    }
    .card {
      max-width: 24rem;
      padding: 2rem;
      border-radius: 1rem;
      background: #111827;
      border: 1px solid #1e293b;
      box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45);
    }
    img { width: 56px; height: 56px; border-radius: 14px; margin-bottom: 1rem; }
    h1 { margin: 0 0 0.5rem; font-size: 1.25rem; }
    p { margin: 0 0 1.25rem; font-size: 0.9rem; line-height: 1.5; color: #94a3b8; }
    button {
      border: 0;
      border-radius: 0.625rem;
      background: #14b8d4;
      color: #081229;
      font-weight: 600;
      font-size: 0.9rem;
      padding: 0.7rem 1.25rem;
      cursor: pointer;
    }
    button:hover { opacity: 0.92; }
  </style>
</head>
<body>
  <div class="card">
    <img src="/icon-192.png" alt="NanoRP" />
    <h1>Can't reach NanoRP</h1>
    <p>Your self-hosted NanoRP server appears to be offline or unreachable right now. Check your connection and try again.</p>
    <button type="button" onclick="location.reload()">Try again</button>
  </div>
</body>
</html>`;

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(PRECACHE_URLS).catch(() => {}))
      .then(() => self.skipWaiting())
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key !== CACHE_NAME)
            .map((key) => caches.delete(key))
        )
      )
      .then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;

  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;

  // Never intercept API calls, uploads, or live reload streams.
  if (
    url.pathname.startsWith("/api/") ||
    url.pathname.startsWith("/avatars/") ||
    url.pathname.startsWith("/attachments/")
  ) {
    return;
  }

  // Navigations: network-first so SSR data is always up-to-date, with an
  // offline fallback page if the server cannot be reached.
  if (request.mode === "navigate") {
    event.respondWith(
      fetch(request).catch(
        () =>
          new Response(OFFLINE_HTML, {
            status: 503,
            headers: { "Content-Type": "text/html; charset=utf-8" },
          })
      )
    );
    return;
  }

  // Compiled WASM/JS/CSS: network-first so server upgrades never hydrate
  // mismatched client bundles, with cache fallback when offline.
  if (url.pathname.startsWith("/pkg/")) {
    event.respondWith(
      caches.open(CACHE_NAME).then((cache) =>
        fetch(request)
          .then((response) => {
            if (response && response.ok) {
              cache.put(request, response.clone());
            }
            return response;
          })
          .catch(() => cache.match(request))
      )
    );
    return;
  }

  // Static icons & manifest: stale-while-revalidate.
  if (PRECACHE_URLS.includes(url.pathname)) {
    event.respondWith(
      caches.open(CACHE_NAME).then((cache) =>
        cache.match(request).then((cached) => {
          const networkFetch = fetch(request)
            .then((response) => {
              if (response && response.ok) {
                cache.put(request, response.clone());
              }
              return response;
            })
            .catch(() => cached);
          return cached || networkFetch;
        })
      )
    );
  }
});
