// Minimal service worker: makes the installed app load instantly offline.
// Static assets are cached on first byte served, then served from cache first.

const CACHE = "protein-v1";

self.addEventListener("install", (event) => {
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;

  // Never cache the API. A cached auth response or food answer would outlive the
  // token or the freshness window the server decided on, and the app cannot
  // invalidate entries it does not know about.
  if (url.pathname.startsWith("/api/")) return;

  // A navigation is the app shell; serve it from the network first so a deploy
  // is picked up on the next load instead of being pinned to an old document.
  if (request.mode === "navigate") {
    event.respondWith(
      fetch(request).catch(async () => {
        const cache = await caches.open(CACHE);
        const cached = await cache.match("/index.html");
        return cached || Response.error();
      })
    );
    return;
  }

  event.respondWith(
    caches.open(CACHE).then(async (cache) => {
      const cached = await cache.match(request);
      if (cached) return cached;
      const fresh = await fetch(request).catch(() => null);
      if (fresh && fresh.ok) {
        cache.put(request, fresh.clone());
      }
      return fresh || cached || Response.error();
    })
  );
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "REMINDER") {
    const { title, body } = event.data;
    self.registration.showNotification(title, {
      body,
      icon: "/icons/icon-192.png",
      badge: "/icons/icon-192.png",
      tag: "protein-reminder",
      renotify: true,
    });
  }
});