// ClipCraft website: small progressive enhancements. The page works fully without this file.
// Nothing here makes a network request. The only thing stored is the light/dark choice made
// with the header button (localStorage, in this browser only).
"use strict";

(function () {
  // Guess the visitor's system from the browser, to name the right installer on the Download
  // button and highlight its install steps. The button always links to the latest release.
  function detectOs() {
    var uaData = navigator.userAgentData;
    var platform = ((uaData && uaData.platform) || navigator.platform || "").toLowerCase();
    var ua = (navigator.userAgent || "").toLowerCase();
    // Phones and tablets get the generic button: ClipCraft is a desktop app.
    if (/android|iphone|ipad|ipod/.test(ua) || (uaData && uaData.mobile)) return null;
    if (platform.indexOf("mac") === 0 || /mac os x/.test(ua)) {
      // iPadOS reports itself as a Mac but has a touch screen.
      if (navigator.maxTouchPoints > 1) return null;
      return "mac";
    }
    if (platform.indexOf("win") === 0 || /windows/.test(ua)) return "windows";
    if (platform.indexOf("linux") !== -1 || /linux|x11|cros/.test(ua)) return "linux";
    return null;
  }

  var labels = {
    mac: { label: "Download for macOS", note: "Universal .dmg for Apple Silicon and Intel, macOS 11 or later." },
    windows: { label: "Download for Windows", note: "64-bit installer (-setup.exe), no administrator rights needed." },
    linux: { label: "Download for Linux", note: ".deb for Debian and Ubuntu, or an .AppImage for anything else." }
  };

  function applyOs() {
    var os = detectOs();
    if (!os) return;
    var info = labels[os];
    var label = document.getElementById("download-label");
    var note = document.getElementById("download-note");
    if (label) label.textContent = info.label;
    if (note) {
      note.textContent = info.note + " ";
      var other = document.createElement("a");
      other.href = "#install";
      other.textContent = "Other systems";
      note.appendChild(other);
    }
    var card = document.querySelector('.install-card[data-os="' + os + '"]');
    if (card) {
      card.classList.add("is-current");
      var heading = card.querySelector("h3");
      if (heading) {
        var badge = document.createElement("span");
        badge.className = "badge";
        badge.textContent = "Your system";
        heading.appendChild(badge);
      }
    }
  }

  // A "Copy" button on each command block marked .copyable. Added here so that visitors
  // without JavaScript never see a button that does nothing.
  function addCopyButtons() {
    if (!navigator.clipboard || !window.isSecureContext) return;
    var blocks = document.querySelectorAll("pre.copyable");
    Array.prototype.forEach.call(blocks, function (pre) {
      var code = pre.querySelector("code");
      if (!code) return;
      var button = document.createElement("button");
      button.type = "button";
      button.className = "copy-button";
      button.textContent = "Copy";
      button.setAttribute("aria-label", "Copy the commands");
      var status = document.createElement("span");
      status.className = "visually-hidden";
      status.setAttribute("role", "status");
      button.addEventListener("click", function () {
        navigator.clipboard.writeText(code.textContent).then(
          function () {
            button.textContent = "Copied";
            status.textContent = "Commands copied to the clipboard";
            setTimeout(function () {
              button.textContent = "Copy";
              status.textContent = "";
            }, 2000);
          },
          function () {
            button.textContent = "Copy failed";
          }
        );
      });
      // The button sits in a wrapper, not in the <pre>, so it stays put when long lines scroll.
      var wrap = document.createElement("div");
      wrap.className = "copy-wrap";
      pre.parentNode.insertBefore(wrap, pre);
      wrap.appendChild(pre);
      wrap.appendChild(button);
      wrap.appendChild(status);
    });
  }

  // The light/dark button in the header. Without a saved choice the page follows the system;
  // a click flips what is showing and remembers it in this browser (localStorage, no cookie).
  function addThemeToggle() {
    var nav = document.querySelector(".site-header nav");
    if (!nav) return;
    var root = document.documentElement;
    var media = window.matchMedia("(prefers-color-scheme: light)");
    var button = document.createElement("button");
    button.type = "button";
    button.className = "theme-toggle";
    var ns = "http://www.w3.org/2000/svg";
    var svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    var path = document.createElementNS(ns, "path");
    svg.appendChild(path);
    button.appendChild(svg);
    var sun = "M12 4V2m0 20v-2m8-8h2M2 12h2m13.7-5.7 1.4-1.4M4.9 19.1l1.400-1.400m0-11.400L4.900 4.900m14.200 14.200-1.400-1.400M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z";
    var moon = "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z";
    function current() {
      return root.getAttribute("data-theme") || (media.matches ? "light" : "dark");
    }
    function paint() {
      var light = current() === "light";
      path.setAttribute("d", light ? moon : sun);
      button.setAttribute("aria-label", light ? "Switch to the dark theme" : "Switch to the light theme");
      button.title = light ? "Dark theme" : "Light theme";
      var meta = document.querySelector('meta[name="theme-color"]');
      if (meta) meta.setAttribute("content", light ? "#fbf8f3" : "#0d0e11");
    }
    button.addEventListener("click", function () {
      var next = current() === "light" ? "dark" : "light";
      root.setAttribute("data-theme", next);
      try {
        localStorage.setItem("clipcraft-theme", next);
      } catch (e) {
        // Not saved; it still applies until the page is closed.
      }
      paint();
    });
    if (media.addEventListener) media.addEventListener("change", paint);
    nav.appendChild(button);
    paint();
  }

  var motion = document.documentElement.classList.contains("motion");

  // Things marked .reveal rise into place the first time they come on screen. Only with
  // motion on (see theme.js); otherwise they are simply there.
  function revealOnScroll() {
    if (!motion) return;
    var items = document.querySelectorAll(".reveal");
    var seen = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          entry.target.classList.add("in");
          seen.unobserve(entry.target);
        });
      },
      { rootMargin: "0px 0px -12% 0px", threshold: 0.08 }
    );
    Array.prototype.forEach.call(items, function (item) {
      seen.observe(item);
    });
  }

  // The chapter dots at the right edge: mark the chapter on screen, and show the dots only
  // while the tour (or what follows it, down to Install) is being read.
  function followChapters() {
    var nav = document.querySelector(".chapters");
    if (!nav || !("IntersectionObserver" in window)) return;
    var links = {};
    Array.prototype.forEach.call(nav.querySelectorAll("a"), function (a) {
      links[a.getAttribute("href").slice(1)] = a;
    });
    var watch = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          Object.keys(links).forEach(function (id) {
            if (id === entry.target.id) links[id].setAttribute("aria-current", "true");
            else links[id].removeAttribute("aria-current");
          });
        });
      },
      { rootMargin: "-45% 0px -45% 0px" }
    );
    Object.keys(links).forEach(function (id) {
      var target = document.getElementById(id);
      if (target) watch.observe(target);
    });
    var from = document.getElementById("capture");
    var to = document.getElementById("install");
    function place() {
      var top = from.getBoundingClientRect().top;
      var bottom = to.getBoundingClientRect().bottom;
      nav.classList.toggle("is-on", top < window.innerHeight * 0.6 && bottom > window.innerHeight * 0.4);
    }
    var queued = false;
    window.addEventListener(
      "scroll",
      function () {
        if (queued) return;
        queued = true;
        requestAnimationFrame(function () {
          queued = false;
          place();
        });
      },
      { passive: true }
    );
    place();
  }

  // The film is not downloaded with the page (preload="none"). With motion on, and unless the
  // visitor asked to save data, it starts (muted) when most of it is on screen and pauses when
  // it leaves. If the visitor pauses it, it stays paused. The controls are always there.
  function playFilmInView() {
    var video = document.getElementById("film-video");
    if (!video || !motion) return;
    var connection = navigator.connection;
    if (connection && connection.saveData) return;
    var byUs = false;
    var stopped = false;
    video.addEventListener("pause", function () {
      if (!byUs && !video.ended) stopped = true;
      byUs = false;
    });
    video.addEventListener("play", function () {
      stopped = false;
    });
    var watch = new IntersectionObserver(
      function (entries) {
        var visible = entries[0].isIntersecting;
        if (visible && video.paused && !stopped && !video.ended) {
          var started = video.play();
          if (started && started.catch) started.catch(function () {});
        } else if (!visible && !video.paused) {
          byUs = true;
          video.pause();
        }
      },
      { threshold: 0.6 }
    );
    watch.observe(video);
  }

  function init() {
    applyOs();
    addCopyButtons();
    addThemeToggle();
    revealOnScroll();
    followChapters();
    playFilmInView();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
