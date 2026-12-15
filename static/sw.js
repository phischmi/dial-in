// dial-in service worker: makes the app installable. It caches nothing –
// the app runs on your own server and always shows current data.
self.addEventListener("install", function () { self.skipWaiting(); });
self.addEventListener("activate", function (e) { e.waitUntil(self.clients.claim()); });
self.addEventListener("fetch", function () {});
