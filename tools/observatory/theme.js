"use strict";
// Apply the saved scheme before stylesheets load, including on read-only servers.
(() => {
  const root = document.documentElement;
  const preference = matchMedia("(prefers-color-scheme: dark)");
  const key = "teros-observatory-theme";
  let saved;
  try {
    saved = localStorage.getItem(key);
  } catch {
    /* Storage may be disabled. The button still works for this page. */
  }
  const apply = () => {
    const dark = saved === "dark" || (!saved && preference.matches);
    root.dataset.theme = dark ? "dark" : "light";
    const button = document.getElementById("theme");
    if (button) {
      button.setAttribute("aria-pressed", String(dark));
      button.title = dark ? "Switch to light mode" : "Switch to dark mode";
      document.dispatchEvent(new Event("themechange"));
    }
  };
  apply();
  preference.addEventListener("change", apply);
  document.addEventListener("DOMContentLoaded", () => {
    apply();
    document.getElementById("theme").onclick = () => {
      saved = root.dataset.theme === "dark" ? "light" : "dark";
      try {
        localStorage.setItem(key, saved);
      } catch {
        /* Session only. */
      }
      apply();
    };
  });
})();
