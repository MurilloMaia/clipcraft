// ClipCraft website: runs before the first paint (a tiny, blocking script in <head>), so the
// page never flashes the wrong palette or shows content that is about to be hidden.
// It makes no network request. The only thing it reads from storage is the light/dark choice
// made with the header button, if any. It is the same file for every language of the site.
"use strict";

(function () {
  var root = document.documentElement;
  root.classList.add("js");

  // A saved choice wins over the system's; without one the stylesheet follows the system.
  try {
    var saved = localStorage.getItem("clipcraft-theme");
    if (saved === "light" || saved === "dark") root.setAttribute("data-theme", saved);
  } catch (e) {
    // Storage can be blocked; the system's choice still applies.
  }

  // All motion on the page hangs on this one class. No class, no motion: that is what
  // visitors who asked their system for reduced motion (and visitors without scripts) get.
  var reduce = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)");
  if (reduce && !reduce.matches && "IntersectionObserver" in window) {
    root.classList.add("motion");
    var stop = function (event) {
      if (event.matches) root.classList.remove("motion");
    };
    if (reduce.addEventListener) reduce.addEventListener("change", stop);
  }
})();
