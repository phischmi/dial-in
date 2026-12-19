// Theme handling: "system" (default) follows the device's light/dark
// setting live, "light" and "dark" override it. Loaded in <head> to avoid
// flashing.
(function () {
  var KEY = "dialin-theme";
  var AUTO = '<svg class="icon-auto" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8 1.75a6.25 6.25 0 0 0 0 12.5z" fill="currentColor"/></svg>';
  var ICON = { system: AUTO, light: "☀︎", dark: "☾" };
  var BAR = { light: "#fbf8f3", dark: "#1d1815" };
  var root = document.documentElement;
  var media = window.matchMedia("(prefers-color-scheme: dark)");

  function mode() {
    var m = null;
    try { m = localStorage.getItem(KEY); } catch (e) {}
    return m === "light" || m === "dark" ? m : "system";
  }
  function effective(m) {
    return m === "system" ? (media.matches ? "dark" : "light") : m;
  }

  // The theme-color metas carry media queries for the system scheme; an
  // explicit mode overrides both so the status bar matches the page.
  function syncBar(m) {
    var metas = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < metas.length; i++) {
      var meta = metas[i];
      if (!meta.dataset.color) meta.dataset.color = meta.getAttribute("content");
      meta.setAttribute("content", m === "system" ? meta.dataset.color : BAR[m]);
    }
  }

  function apply(m) {
    if (m === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", m);
    syncBar(m);
    var btn = document.getElementById("theme-toggle");
    if (btn) {
      btn.innerHTML = ICON[m];
      var label = btn.getAttribute("aria-label").split(":")[0] + ": " + (btn.dataset["label" + m.charAt(0).toUpperCase() + m.slice(1)] || m);
      btn.title = label;
      btn.setAttribute("aria-label", label);
    }
    var choices = document.querySelectorAll("[data-theme-choice]");
    for (var i = 0; i < choices.length; i++) {
      var on = choices[i].getAttribute("data-theme-choice") === m;
      choices[i].classList.toggle("primary", on);
      choices[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
  }

  function choose(m) {
    try {
      if (m === "system") localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, m);
    } catch (e) {}
    apply(m);
  }

  apply(mode());
  // Switching the theme in another tab, or the device switching between day
  // and night, updates this page too.
  window.addEventListener("storage", function (e) { if (e.key === KEY) apply(mode()); });
  if (media.addEventListener) media.addEventListener("change", function () { apply(mode()); });

  document.addEventListener("DOMContentLoaded", function () {
    apply(mode());
    var btn = document.getElementById("theme-toggle");
    if (btn) btn.addEventListener("click", function () {
      // system -> the opposite of what the system shows -> the other one -> system
      var m = mode(), sys = effective("system");
      var other = sys === "dark" ? "light" : "dark";
      choose(m === "system" ? other : m === other ? sys : "system");
    });
    document.addEventListener("click", function (e) {
      var c = e.target.closest && e.target.closest("[data-theme-choice]");
      if (c) choose(c.getAttribute("data-theme-choice"));
    });
  });
})();

// Small helpers for forms. Everything works without JavaScript too; this
// only makes it quicker on a phone.
(function () {
  // Photos are scaled down in the browser before upload: a phone photo of
  // 4–12 MB becomes a JPEG of a few hundred KB, enough for OCR.
  var MAX_SIDE = 2000;
  var QUALITY = 0.85;

  // A smaller JPEG of an image file, or the file itself when it is small
  // enough already or the browser can't scale it.
  function resizeFile(file) {
    if (!file || !file.type || file.type.indexOf("image/") !== 0 || !window.createImageBitmap) {
      return Promise.resolve(file);
    }
    return createImageBitmap(file, { imageOrientation: "from-image" }).then(function (bmp) {
      var scale = Math.min(1, MAX_SIDE / Math.max(bmp.width, bmp.height));
      if (scale === 1 && file.type === "image/jpeg" && file.size < 1500000) return file;
      var c = document.createElement("canvas");
      c.width = Math.round(bmp.width * scale);
      c.height = Math.round(bmp.height * scale);
      c.getContext("2d").drawImage(bmp, 0, 0, c.width, c.height);
      return new Promise(function (resolve) {
        c.toBlob(function (blob) {
          resolve(blob ? new File([blob], "photo.jpg", { type: "image/jpeg" }) : file);
        }, "image/jpeg", QUALITY);
      });
    }).catch(function () { return file; });
  }

  function setFiles(input, files) {
    if (!window.DataTransfer) return;
    var dt = new DataTransfer();
    files.forEach(function (f) { dt.items.add(f); });
    input.files = dt.files;
  }

  // Scale the chosen photos down. An input with `multiple` collects photos
  // over several picks (take one, then the next) up to data-max. A helper
  // input with data-target (the camera button: Android offers no camera for
  // a `multiple` input) adds its photo to that input instead.
  // Resolves to the input that now holds the photos.
  function resize(picker) {
    var input = document.getElementById(picker.getAttribute("data-target")) || picker;
    var picked = Array.prototype.slice.call(picker.files || []);
    var kept = input.multiple ? (input._photos || []) : [];
    return Promise.all(picked.map(resizeFile)).then(function (files) {
      var max = parseInt(input.getAttribute("data-max"), 10) || 1;
      var all = kept.concat(files).slice(0, input.multiple ? max : 1);
      input._photos = all;
      setFiles(input, all);
      if (picker !== input) picker.value = "";
      return input;
    });
  }

  function preview(input) {
    if (input.multiple) return thumbs(input);
    var zone = input.closest(".dropzone");
    var img = zone && zone.querySelector("img.preview");
    if (!img || !input.files || !input.files[0]) return;
    img.src = URL.createObjectURL(input.files[0]);
    img.hidden = false;
    var text = zone.querySelector(".dropzone-text");
    if (text) text.hidden = true;
  }

  // Thumbnails of the collected photos, each with a button to drop it.
  function thumbs(input) {
    var box = document.querySelector('[data-thumbs-for="' + input.id + '"]');
    if (!box) return;
    var photos = input._photos || [];
    var max = parseInt(input.getAttribute("data-max"), 10) || 1;
    box.innerHTML = "";
    photos.forEach(function (f, i) {
      var item = document.createElement("div");
      item.className = "thumb";
      var img = document.createElement("img");
      img.src = URL.createObjectURL(f);
      img.alt = "";
      var del = document.createElement("button");
      del.type = "button";
      del.className = "thumb-remove";
      del.textContent = "✕";
      del.setAttribute("aria-label", box.getAttribute("data-remove-label") || "✕");
      del.addEventListener("click", function () {
        photos.splice(i, 1);
        input._photos = photos;
        setFiles(input, photos);
        thumbs(input);
      });
      item.appendChild(img);
      item.appendChild(del);
      box.appendChild(item);
    });
    box.hidden = photos.length === 0;
    var zone = input.closest(".dropzone");
    if (zone) {
      zone.hidden = photos.length >= max;
      zone.classList.toggle("compact", photos.length > 0);
      var text = zone.querySelector(".dropzone-text");
      if (text) {
        if (!text.dataset.first) text.dataset.first = text.textContent;
        text.textContent = photos.length ? text.dataset.more + " (" + photos.length + "/" + max + ")" : text.dataset.first;
      }
    }
  }

  // Grind stepper: step size and range come from the selected setup.
  function setupOption() {
    var sel = document.getElementById("setup_id");
    return sel && sel.options[sel.selectedIndex];
  }
  function decimals(x) {
    var s = String(x), i = s.indexOf(".");
    return i < 0 ? 0 : s.length - i - 1;
  }
  function stepGrind(dir) {
    var input = document.getElementById("grind");
    if (!input) return;
    var o = setupOption();
    var step = parseFloat(o && o.dataset.step) || 1;
    var min = parseFloat(o && o.dataset.min);
    var max = parseFloat(o && o.dataset.max);
    var v = parseFloat(String(input.value).replace(",", "."));
    if (isNaN(v)) v = isNaN(min) ? 0 : min;
    v = v + dir * step;
    if (!isNaN(min)) v = Math.max(min, v);
    if (!isNaN(max)) v = Math.min(max, v);
    input.value = v.toFixed(decimals(step));
  }

  document.addEventListener("change", function (e) {
    var input = e.target;
    if (input.matches && input.matches("input[type=file][data-resize]")) {
      var form = input.form;
      resize(input).then(function (target) {
        preview(target);
        if (form && form.classList.contains("auto-submit")) form.submit();
      });
    }
  });

  document.addEventListener("click", function (e) {
    var t = e.target.closest && e.target.closest("[data-step],[data-set-grind]");
    if (!t) return;
    if (t.hasAttribute("data-step")) stepGrind(parseInt(t.getAttribute("data-step"), 10));
    if (t.hasAttribute("data-set-grind")) {
      var input = document.getElementById("grind");
      if (input) input.value = t.getAttribute("data-set-grind");
    }
  });

  document.addEventListener("submit", function (e) {
    var f = e.target;
    var msg = f.getAttribute("data-confirm");
    if (msg && !window.confirm(msg)) {
      e.preventDefault();
      return;
    }
    if (f.hasAttribute("data-busy")) f.classList.add("busy");
  });

  // Installed app: register the service worker (it caches nothing).
  if ("serviceWorker" in navigator) {
    window.addEventListener("load", function () {
      navigator.serviceWorker.register("/sw.js").catch(function () {});
    });
  }
})();
