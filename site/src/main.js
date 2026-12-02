// ClipCraft website: small progressive enhancements. The page works fully without this file.
// Nothing here makes a network request or stores anything.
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

  function init() {
    applyOs();
    addCopyButtons();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
