(function () {
  "use strict";

  var THEME_STORAGE_KEY = "fulgens-theme";
  var THEMES = ["dark", "light", "amoled"];

  function applyTheme(theme) {
    if (THEMES.indexOf(theme) === -1) return;
    var link = document.querySelector('link[href^="theme.css"]');
    if (!link) return;
    var href = "theme.css?theme=" + encodeURIComponent(theme);
    if (link.getAttribute("href") !== href) link.setAttribute("href", href);
  }

  window.addEventListener("storage", function (event) {
    if (event.key === THEME_STORAGE_KEY && event.newValue) applyTheme(event.newValue);
  });

  function applyStrings(strings) {
    document.querySelectorAll("[data-i18n]").forEach(function (element) {
      var value = strings[element.getAttribute("data-i18n")];
      if (typeof value === "string" && value !== "") {
        element.textContent = value;
      }
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach(function (element) {
      var value = strings[element.getAttribute("data-i18n-placeholder")];
      if (typeof value === "string" && value !== "") {
        element.placeholder = value;
        element.setAttribute("aria-label", value);
      }
    });
    if (typeof strings["app-name"] === "string" && strings["app-name"] !== "") {
      document.title = strings["app-name"];
    }
  }

  function loadStrings() {
    fetch("i18n.json", { cache: "no-store" })
      .then(function (response) {
        return response.ok ? response.json() : null;
      })
      .then(function (strings) {
        if (!strings || typeof strings !== "object") return;
        applyStrings(strings);
      })
      .catch(function () {
        // Keep the English fallbacks that are already in the markup.
      });
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", loadStrings, { once: true });
  } else {
    loadStrings();
  }
})();
