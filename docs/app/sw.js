// Supaya TStamp bisa dipasang dan dibuka tanpa internet. Halaman: jaringan dulu, lalu simpanan. Aset ber-hash: simpanan dulu.
const SIMPANAN = 'tstamp-v1';
const INDUK = new URL('./', self.location).href;

// Simpan semua aset versi baru dulu, baru halamannya, supaya mode luring tidak pernah setengah jadi.
async function perbarui(res) {
  const html = await res.clone().text();
  const aset = [...new Set(html.match(/[\w-]+-[0-9a-f]{12,}(?:_bg)?\.(?:js|wasm|png)/g) || [])];
  const tetap = ['manifest.webmanifest', 'icon-192.png', 'icon-512.png', 'icon-maskable.png'];
  const c = await caches.open(SIMPANAN);
  const perlu = [...aset, ...tetap].map((f) => new URL(f, INDUK).href);
  await Promise.all(perlu.map(async (u) => { if (!(await c.match(u))) await c.add(u); }));
  await c.put(INDUK, res);
  for (const k of await c.keys()) if (k.url !== INDUK && !perlu.includes(k.url)) await c.delete(k);
}

self.addEventListener('install', (e) => {
  self.skipWaiting();
  e.waitUntil(fetch(INDUK, { cache: 'no-cache' }).then((r) => { if (!r.ok) throw new Error(r.status); return perbarui(r); }));
});
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (e) => {
  if (e.request.method !== 'GET' || !e.request.url.startsWith(INDUK)) return;
  if (e.request.mode === 'navigate') {
    e.respondWith(fetch(e.request).then((r) => {
      if (r.ok) e.waitUntil(perbarui(r.clone()).catch(() => {}));
      return r;
    }).catch(async () => (await caches.match(INDUK)) || Response.error()));
  } else {
    e.respondWith(caches.match(e.request, { ignoreVary: true }).then((r) => r || fetch(e.request)));
  }
});
