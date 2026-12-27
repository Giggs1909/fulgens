(function () {
  "use strict";

  var START_URL = "fulgens://localhost/start.html";
  var THEMES = ["dark", "light", "amoled"];
  var DENSITIES = ["compact", "comfortable", "spacious"];
  var TAB_STYLES = ["rounded", "square", "pill"];
  var PANELS = ["shields", "downloads", "library", "settings"];
  var SHIELD_LEVELS = ["off", "relaxed", "standard", "strict"];
  var DOWNLOAD_STATES = ["queued", "running", "paused", "completed", "failed", "canceled"];

  var SHIELD_LEVEL_FALLBACK = {
    off: "Off",
    relaxed: "Relaxed",
    standard: "Standard",
    strict: "Strict"
  };

  var SHIELD_DESC_FALLBACK = {
    off: "No blocking on this site.",
    relaxed: "Blocks scripts and XHR requests only.",
    standard: "Blocks ads, trackers, and most third-party requests.",
    strict: "Blocks all requests, including top-level navigations."
  };

  var DOWNLOAD_STATE_FALLBACK = {
    queued: "Queued",
    running: "Downloading",
    paused: "Paused",
    completed: "Completed",
    failed: "Failed",
    canceled: "Canceled"
  };

  function byId(id) {
    return document.getElementById(id);
  }

  var tabsEl = byId("tabs");
  var template = byId("tab-template");
  var newTabButton = byId("new-tab");
  var backButton = byId("back");
  var forwardButton = byId("forward");
  var reloadButton = byId("reload");
  var themeButton = byId("theme-toggle");
  var readerButton = byId("reader-button");
  var themeLink = byId("theme-css");
  var omniboxForm = byId("omnibox-form");
  var omnibox = byId("omnibox");

  var shieldsButton = byId("shields-button");
  var downloadsButton = byId("downloads-button");
  var libraryButton = byId("library-button");
  var menuButton = byId("menu-button");

  var omniboxSuggestions = byId("omnibox-suggestions");
  var palette = byId("palette");
  var paletteInput = byId("palette-input");
  var paletteList = byId("palette-list");
  var paletteEmpty = byId("palette-empty");
  var findBar = byId("find-bar");
  var findInput = byId("find-input");
  var findPrev = byId("find-prev");
  var findNext = byId("find-next");
  var findClose = byId("find-close");

  var panelSections = {
    shields: byId("panel-shields"),
    downloads: byId("panel-downloads"),
    library: byId("panel-library"),
    settings: byId("panel-settings")
  };
  var panelTriggers = {
    shields: shieldsButton,
    downloads: downloadsButton,
    library: libraryButton,
    settings: menuButton
  };

  var shieldLevelButtons = Array.prototype.slice.call(document.querySelectorAll("[data-shield-level]"));
  var shieldsHost = byId("shields-host");
  var shieldsNoSite = byId("shields-nosite");
  var shieldsLevelValue = byId("shields-level-value");
  var shieldsBlocked = byId("shields-blocked");
  var shieldsLists = byId("shields-lists");
  var shieldsUpdated = byId("shields-updated");
  var shieldsLevelDesc = byId("shields-level-desc");
  var shieldsRefreshButton = byId("shields-refresh");
  var shieldsBadge = byId("shields-badge");
  var shieldsZapButton = byId("shields-zap");
  var modsList = byId("mods-list");

  var downloadAddForm = byId("download-add-form");
  var downloadUrlInput = byId("download-url");
  var downloadConnectionsSelect = byId("download-connections");
  var downloadPasteButton = byId("download-paste");
  var downloadsOpenFolder = byId("downloads-open-folder");
  var downloadsList = byId("downloads-list");
  var downloadsEmpty = byId("downloads-empty");

  var libraryTabsEl = byId("library-tabs");
  var libraryTabButtons = Array.prototype.slice.call(document.querySelectorAll("[data-library-tab]"));
  var bookmarksPanel = byId("library-bookmarks-panel");
  var historyPanel = byId("library-history-panel");
  var currentTitleEl = byId("library-current-title");
  var currentUrlEl = byId("library-current-url");
  var bookmarkToggle = byId("bookmark-toggle");
  var bookmarksList = byId("bookmarks-list");
  var bookmarksEmpty = byId("bookmarks-empty");
  var historyClearButton = byId("history-clear");
  var historyList = byId("history-list");
  var historyEmpty = byId("history-empty");

  var themeButtons = Array.prototype.slice.call(document.querySelectorAll("#settings-theme [data-theme]"));
  var densityButtons = Array.prototype.slice.call(document.querySelectorAll("#settings-density [data-density]"));
  var tabStyleButtons = Array.prototype.slice.call(document.querySelectorAll("#settings-tab-style [data-tab-style]"));
  var uiScaleInput = byId("ui-scale-input");
  var accentInput = byId("accent-input");
  var accentReset = byId("accent-reset");
  var monochromeIconsToggle = byId("monochrome-icons-toggle");
  var reduceMotionToggle = byId("reduce-motion-toggle");
  var settingsNeedsTab = Array.prototype.slice.call(document.querySelectorAll("#panel-settings [data-needs-tab]"));
  var settingsVersion = byId("settings-version");
  var httpsOnlyToggle = byId("https-only-toggle");
  var speedLimitInput = byId("speed-limit-input");
  var verticalTabsToggle = byId("vertical-tabs-toggle");
  var splitViewToggle = byId("split-view-toggle");
  var clearDataButton = byId("clear-data");
  var clearConfirmTimer = null;

  var i18nText = [];
  var i18nLabels = [];
  var i18nPlaceholders = [];
  document.querySelectorAll("[data-i18n]").forEach(function (element) {
    i18nText.push({
      el: element,
      key: element.getAttribute("data-i18n"),
      fallback: element.textContent
    });
  });
  document.querySelectorAll("[data-i18n-label]").forEach(function (element) {
    i18nLabels.push({
      el: element,
      key: element.getAttribute("data-i18n-label"),
      fallback: element.getAttribute("aria-label") || ""
    });
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach(function (element) {
    i18nPlaceholders.push({
      el: element,
      key: element.getAttribute("data-i18n-placeholder"),
      fallback: element.getAttribute("placeholder") || ""
    });
  });

  var tabElements = new Map();
  var mouseDownInOmnibox = false;

  var state = {
    snapshot: { tabs: [], active_id: null, theme: null, strings: {} },
    strings: {},
    stringsRev: 0,
    activeId: null,
    activeUrl: "",
    activeTitle: "",
    appliedTheme: null,
    appliedThemeKey: null,
    accent: null,
    density: "comfortable",
    uiScale: 100,
    tabStyle: "rounded",
    monochromeIcons: false,
    reduceMotion: false,
    omniboxDirty: false,
    focusOmniboxOnUpdate: false,
    focusActiveOnUpdate: false,
    panel: "none",
    httpsOnly: true,
    speedLimitKbps: 0,
    verticalTabs: false,
    splitView: false,
    libraryTab: "bookmarks",
    mods: [],
    downloads: [],
    bookmarks: [],
    history: [],
    closed: [],
    clearConfirm: false,
    pendingClearConfirm: false,
    paletteOpen: false,
    paletteQuery: "",
    paletteActive: -1,
    paletteItems: [],
    paletteReturnFocus: null,
    findOpen: false,
    findReturnFocus: null,
    suggestions: [],
    suggestIndex: -1
  };

  function send(command) {
    if (!window.ipc || typeof window.ipc.postMessage !== "function") return;
    try {
      window.ipc.postMessage(JSON.stringify(command));
    } catch (error) {
      console.error("fulgens: failed to send command", error);
    }
  }

  function displayUrlFor(url) {
    return url === START_URL ? "" : (url || "");
  }

  function setLabel(element, text) {
    if (!element || typeof text !== "string" || text === "") return;
    element.setAttribute("aria-label", text);
    element.title = text;
  }

  function reducedMotion() {
    return typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function t(key, fallback) {
    var value = state.strings[key];
    return typeof value === "string" && value !== "" ? value : fallback;
  }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null && text !== "") node.textContent = String(text);
    return node;
  }

  function formatBytes(value) {
    var bytes = Number(value);
    if (!isFinite(bytes) || bytes <= 0) return "0 B";
    var units = ["B", "KB", "MB", "GB", "TB"];
    var index = 0;
    while (bytes >= 1024 && index < units.length - 1) {
      bytes /= 1024;
      index += 1;
    }
    if (index === 0) return Math.round(bytes) + " B";
    return (bytes >= 100 ? bytes.toFixed(0) : bytes.toFixed(1)) + " " + units[index];
  }

  function formatEta(seconds) {
    var total = Math.max(0, Math.ceil(Number(seconds) || 0));
    var pad = function (value) { return value < 10 ? "0" + value : String(value); };
    var hours = Math.floor(total / 3600);
    var minutes = Math.floor((total % 3600) / 60);
    var secs = total % 60;
    if (hours > 0) return hours + ":" + pad(minutes) + ":" + pad(secs);
    return pad(minutes) + ":" + pad(secs);
  }

  function hostFromUrl(url) {
    if (typeof url !== "string" || url === "") return "";
    try {
      var parsed = new URL(url);
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return "";
      return parsed.hostname || "";
    } catch (error) {
      return "";
    }
  }

  function fileNameFromUrl(url) {
    if (typeof url !== "string" || url === "") return "";
    try {
      var parsed = new URL(url);
      var segment = parsed.pathname.split("/").filter(Boolean).pop() || "";
      try {
        return decodeURIComponent(segment);
      } catch (error) {
        return segment;
      }
    } catch (error) {
      return "";
    }
  }

  function normalizeLinks(raw) {
    if (!Array.isArray(raw)) return [];
    var out = [];
    raw.forEach(function (item) {
      if (!item || typeof item !== "object") return;
      if (typeof item.url !== "string" || item.url === "") return;
      out.push({
        url: item.url,
        title: typeof item.title === "string" ? item.title : ""
      });
    });
    return out;
  }

  function mergeLinkEntries(primary, secondary) {
    var seen = new Set();
    var out = [];
    var add = function (item) {
      if (!item || typeof item.url !== "string" || item.url === "" || seen.has(item.url)) return;
      seen.add(item.url);
      out.push({ url: item.url, title: typeof item.title === "string" ? item.title : "" });
    };
    (primary || []).forEach(add);
    (secondary || []).forEach(add);
    return out;
  }

  function matchesQuery(haystack, query) {
    var q = typeof query === "string" ? query.trim().toLowerCase() : "";
    if (!q) return true;
    var text = typeof haystack === "string" ? haystack.toLowerCase() : "";
    if (text.indexOf(q) !== -1) return true;
    var qi = 0;
    for (var i = 0; i < text.length && qi < q.length; i += 1) {
      if (text.charAt(i) === q.charAt(qi)) qi += 1;
    }
    return qi === q.length;
  }

  function isEditableTarget(target) {
    if (!(target instanceof Element)) return false;
    var tag = target.tagName;
    if (tag === "TEXTAREA" || tag === "SELECT") return true;
    if (tag === "INPUT") {
      var type = (target.getAttribute("type") || "text").toLowerCase();
      return ["button", "submit", "reset", "checkbox", "radio", "range", "color", "file", "image"].indexOf(type) === -1;
    }
    return target.isContentEditable === true;
  }

  function canRestoreFocus(element) {
    return Boolean(element) &&
      element !== document.body &&
      document.contains(element) &&
      !element.hidden &&
      !element.disabled &&
      element.getClientRects().length > 0;
  }

  function copyText(text) {
    if (typeof text !== "string" || text === "") return;
    var fallback = function () {
      var area = null;
      try {
        area = document.createElement("textarea");
        area.value = text;
        area.setAttribute("readonly", "");
        area.className = "clipboard-proxy";
        document.body.appendChild(area);
        area.select();
        try {
          document.execCommand("copy");
        } catch (error) {
          // Clipboard access is best-effort.
        }
      } catch (error) {
        // Clipboard access is best-effort.
      } finally {
        if (area && area.parentNode) area.parentNode.removeChild(area);
      }
    };
    try {
      if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
        navigator.clipboard.writeText(text).catch(fallback);
        return;
      }
    } catch (error) {
      // Fall through to the selection-based copy.
    }
    fallback();
  }

  function toBytes(value) {
    return typeof value === "number" && isFinite(value) && value > 0 ? value : 0;
  }

  function normalizeDownloads(raw) {
    if (!Array.isArray(raw)) return [];
    var out = [];
    raw.forEach(function (item) {
      if (!item || typeof item !== "object") return;
      var conn = Number(item.connections);
      out.push({
        id: item.id,
        file_name: typeof item.file_name === "string" ? item.file_name : "",
        url: typeof item.url === "string" ? item.url : "",
        state: typeof item.state === "string" ? item.state.toLowerCase() : "",
        downloaded: toBytes(item.downloaded),
        total: toBytes(item.total),
        bytes_per_sec: toBytes(item.bytes_per_sec),
        connections: isFinite(conn) && conn > 0 ? conn : 0,
        error: typeof item.error === "string" ? item.error : ""
      });
    });
    return out;
  }

  // -------------------------------------------------------------------------
  // Strings and theme
  // -------------------------------------------------------------------------

  function mergeStrings(next) {
    if (!next || typeof next !== "object") return;
    var merged = {};
    var changed = false;
    var key;
    for (key in state.strings) {
      if (Object.prototype.hasOwnProperty.call(state.strings, key)) {
        merged[key] = state.strings[key];
      }
    }
    for (key in next) {
      if (Object.prototype.hasOwnProperty.call(next, key) && typeof next[key] === "string") {
        if (merged[key] !== next[key]) changed = true;
        merged[key] = next[key];
      }
    }
    state.strings = merged;
    if (changed) state.stringsRev += 1;
  }

  function applyStrings() {
    var strings = state.strings;
    if (strings.app_name) document.title = strings.app_name;
    if (strings.tab_new) setLabel(newTabButton, strings.tab_new);
    if (strings.omnibox_placeholder) {
      omnibox.placeholder = strings.omnibox_placeholder;
      setLabel(omnibox, strings.omnibox_placeholder);
    }
    setLabel(backButton, strings.toolbar_back);
    setLabel(forwardButton, strings.toolbar_forward);
    setLabel(reloadButton, strings.toolbar_reload);
    setLabel(themeButton, strings.theme_toggle);
    setLabel(shieldsButton, strings.toolbar_shields);
    setLabel(downloadsButton, strings.toolbar_downloads);
    setLabel(libraryButton, strings.toolbar_library);
    setLabel(menuButton, strings.toolbar_menu);
    tabElements.forEach(function (entry) {
      setLabel(entry.close, strings.tab_close);
    });
    i18nText.forEach(function (item) {
      item.el.textContent = t(item.key, item.fallback);
    });
    i18nLabels.forEach(function (item) {
      var text = t(item.key, item.fallback);
      item.el.setAttribute("aria-label", text);
      item.el.title = text;
    });
    i18nPlaceholders.forEach(function (item) {
      var text = t(item.key, item.fallback);
      item.el.placeholder = text;
      setLabel(item.el, text);
    });
    if (!state.clearConfirm) {
      clearDataButton.textContent = t("settings_clear_data", "Clear browsing data");
    }
  }

  function applyTheme(theme, accent) {
    if (THEMES.indexOf(theme) === -1) return;
    var accentKey = typeof accent === "string" ? accent : "";
    var key = theme + "|" + accentKey;
    if (state.appliedThemeKey === key) return;
    state.appliedThemeKey = key;
    state.appliedTheme = theme;
    document.documentElement.dataset.theme = theme;
    if (themeLink) {
      themeLink.href = "theme.css?theme=" + encodeURIComponent(theme) +
        (accentKey ? "&accent=" + encodeURIComponent(accentKey) : "");
    }
    try {
      // Built-in pages (the start page) listen for this to reload theme.css live.
      window.localStorage.setItem("fulgens-theme", theme);
    } catch (error) {
      // Storage may be unavailable; built-in pages then pick the theme up on reload.
    }
  }

  function applyAppearance() {
    var root = document.documentElement;
    root.dataset.density = state.density;
    root.dataset.tabStyle = state.tabStyle;
    root.dataset.monochromeIcons = state.monochromeIcons === true ? "true" : "false";
    root.dataset.reduceMotion = state.reduceMotion === true ? "true" : "false";
    root.style.zoom = String(state.uiScale / 100);
  }

  // -------------------------------------------------------------------------
  // Tabs
  // -------------------------------------------------------------------------

  function createEntry(id) {
    var fragment = template.content.cloneNode(true);
    var root = fragment.querySelector(".tab");
    var main = root.querySelector(".tab-main");
    var close = root.querySelector(".tab-close");
    var titleEl = root.querySelector(".tab-title");
    var entry = {
      id: id,
      root: root,
      main: main,
      close: close,
      titleEl: titleEl,
      fallbackTitle: titleEl.textContent || ""
    };
    root.dataset.tabId = String(id);
    main.addEventListener("click", function () {
      send({ cmd: "activate_tab", id: id });
    });
    close.addEventListener("click", function (event) {
      event.stopPropagation();
      closeTab(id);
    });
    tabElements.set(id, entry);
    tabsEl.appendChild(root);
    return entry;
  }

  function applyTab(entry, tab, isActive) {
    var title = typeof tab.title === "string" && tab.title !== ""
      ? tab.title
      : (state.strings.untitled || entry.fallbackTitle);
    entry.titleEl.textContent = title;
    entry.main.title = title;
    entry.main.setAttribute("aria-selected", isActive ? "true" : "false");
    entry.main.tabIndex = isActive ? 0 : -1;
    entry.close.tabIndex = isActive ? 0 : -1;
    entry.root.classList.toggle("is-active", isActive);
    entry.root.classList.toggle("is-loading", Boolean(tab.loading));
  }

  function removeEntry(entry) {
    var root = entry.root;
    if (reducedMotion()) {
      root.remove();
      return;
    }
    var done = false;
    var finish = function () {
      if (done) return;
      done = true;
      root.remove();
    };
    root.classList.add("is-closing");
    root.querySelectorAll("button").forEach(function (button) {
      button.tabIndex = -1;
    });
    root.addEventListener("animationend", function (event) {
      if (event.target === root) finish();
    });
    window.setTimeout(finish, 320);
  }

  function reconcileTabs(tabs, activeId) {
    var seen = new Set();
    var previousRoot = null;

    tabs.forEach(function (tab) {
      seen.add(tab.id);
      var entry = tabElements.get(tab.id);
      if (!entry) {
        entry = createEntry(tab.id);
        setLabel(entry.close, state.strings.tab_close);
      }
      if (previousRoot === null) {
        if (tabsEl.firstElementChild !== entry.root) {
          tabsEl.insertBefore(entry.root, tabsEl.firstElementChild);
        }
      } else if (previousRoot.nextElementSibling !== entry.root) {
        tabsEl.insertBefore(entry.root, previousRoot.nextElementSibling);
      }
      previousRoot = entry.root;
      applyTab(entry, tab, tab.id === activeId);
    });

    Array.from(tabElements.keys()).forEach(function (id) {
      if (seen.has(id)) return;
      var entry = tabElements.get(id);
      if (entry.root.contains(document.activeElement)) {
        state.focusActiveOnUpdate = true;
      }
      tabElements.delete(id);
      removeEntry(entry);
    });
  }

  function closeTab(id) {
    if (tabsEl.contains(document.activeElement)) {
      state.focusActiveOnUpdate = true;
    }
    send({ cmd: "close_tab", id: id });
  }

  function requestNewTab() {
    state.focusOmniboxOnUpdate = true;
    send({ cmd: "new_tab" });
  }

  function activateTabFromList(id) {
    if (id === state.activeId) {
      focusActiveTab();
      return;
    }
    state.focusActiveOnUpdate = true;
    send({ cmd: "activate_tab", id: id });
  }

  function focusActiveTab() {
    if (state.activeId === null) return;
    var entry = tabElements.get(state.activeId);
    if (!entry) return;
    entry.main.focus();
  }

  function cycleActiveTab(step) {
    var tabs = state.snapshot.tabs;
    if (!tabs.length) return;
    var index = tabs.findIndex(function (tab) { return tab.id === state.activeId; });
    if (index === -1) index = 0;
    var next = (index + step + tabs.length) % tabs.length;
    activateTabFromList(tabs[next].id);
  }

  function handleTabListKeydown(event) {
    if (!(event.target instanceof Element)) return;
    var main = event.target.closest(".tab-main");
    if (!main) return;
    var root = main.closest(".tab");
    if (!root) return;
    var id = Number(root.dataset.tabId);
    var tabs = state.snapshot.tabs;
    var index = tabs.findIndex(function (tab) { return tab.id === id; });
    if (index === -1) return;
    var nextIndex = -1;
    switch (event.key) {
      case "ArrowRight":
        nextIndex = (index + 1) % tabs.length;
        break;
      case "ArrowLeft":
        nextIndex = (index - 1 + tabs.length) % tabs.length;
        break;
      case "Home":
        nextIndex = 0;
        break;
      case "End":
        nextIndex = tabs.length - 1;
        break;
      case "Delete":
      case "Backspace":
        event.preventDefault();
        closeTab(id);
        return;
      default:
        return;
    }
    event.preventDefault();
    activateTabFromList(tabs[nextIndex].id);
  }

  // -------------------------------------------------------------------------
  // Toolbar and omnibox
  // -------------------------------------------------------------------------

  function syncOmnibox() {
    if (document.activeElement === omnibox && state.omniboxDirty) return;
    omnibox.value = displayUrlFor(state.activeUrl);
  }

  function focusOmnibox() {
    state.omniboxDirty = false;
    omnibox.focus();
    omnibox.select();
  }

  function reconcileChrome(tabs, activeId) {
    var activeTab = null;
    if (activeId !== null && activeId !== undefined) {
      activeTab = tabs.find(function (tab) { return tab.id === activeId; }) || null;
    }
    state.activeId = activeTab ? activeTab.id : null;
    state.activeUrl = activeTab && typeof activeTab.url === "string" ? activeTab.url : "";
    state.activeTitle = activeTab
      ? (typeof activeTab.title === "string" && activeTab.title !== ""
        ? activeTab.title
        : t("untitled", "Untitled"))
      : "";
    backButton.disabled = !(activeTab && activeTab.can_back === true);
    forwardButton.disabled = !(activeTab && activeTab.can_forward === true);
    reloadButton.disabled = !activeTab;
    syncOmnibox();
    return activeTab;
  }

  function filterSuggestions(query) {
    var q = typeof query === "string" ? query.trim() : "";
    if (!q) return [];
    return mergeLinkEntries(state.history, state.bookmarks).filter(function (item) {
      var host = hostFromUrl(item.url);
      return matchesQuery(item.title, q) || matchesQuery(item.url, q) || (host !== "" && matchesQuery(host, q));
    }).slice(0, 6);
  }

  function hideOmniboxSuggestions() {
    if (!omniboxSuggestions) return;
    omniboxSuggestions.hidden = true;
    while (omniboxSuggestions.firstChild) omniboxSuggestions.removeChild(omniboxSuggestions.firstChild);
    state.suggestions = [];
    state.suggestIndex = -1;
    omnibox.setAttribute("aria-expanded", "false");
    omnibox.removeAttribute("aria-activedescendant");
  }

  function setSuggestionIndex(index) {
    var count = state.suggestions.length;
    if (!count) return;
    if (index < 0) index = count - 1;
    if (index >= count) index = 0;
    state.suggestIndex = index;
    Array.prototype.forEach.call(omniboxSuggestions.querySelectorAll("[data-suggest-index]"), function (option) {
      option.setAttribute("aria-selected", option.getAttribute("data-suggest-index") === String(index) ? "true" : "false");
    });
    omnibox.setAttribute("aria-activedescendant", "omnibox-suggestion-" + index);
    var active = omniboxSuggestions.querySelector('[data-suggest-index="' + index + '"]');
    if (active && typeof active.scrollIntoView === "function") {
      active.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }

  function renderSuggestions() {
    if (!omniboxSuggestions) return;
    if (document.activeElement !== omnibox || !omnibox.value.trim()) {
      hideOmniboxSuggestions();
      return;
    }
    var items = filterSuggestions(omnibox.value);
    if (!items.length) {
      hideOmniboxSuggestions();
      return;
    }
    state.suggestions = items;
    if (state.suggestIndex >= items.length) state.suggestIndex = -1;
    var fragment = document.createDocumentFragment();
    items.forEach(function (item, index) {
      var titleText = item.title || hostFromUrl(item.url) || item.url;
      var option = el("div", "omnibox-suggestion");
      option.id = "omnibox-suggestion-" + index;
      option.setAttribute("role", "option");
      option.setAttribute("aria-selected", index === state.suggestIndex ? "true" : "false");
      option.setAttribute("data-suggest-index", String(index));
      option.title = titleText + (item.url !== titleText ? " \u2014 " + item.url : "");
      var titleEl = el("span", "omnibox-suggestion-title", titleText);
      titleEl.title = titleText;
      option.appendChild(titleEl);
      var urlEl = el("span", "omnibox-suggestion-url", item.url);
      urlEl.title = item.url;
      option.appendChild(urlEl);
      fragment.appendChild(option);
    });
    while (omniboxSuggestions.firstChild) omniboxSuggestions.removeChild(omniboxSuggestions.firstChild);
    omniboxSuggestions.appendChild(fragment);
    omniboxSuggestions.hidden = false;
    omnibox.setAttribute("aria-expanded", "true");
    if (state.suggestIndex >= 0) setSuggestionIndex(state.suggestIndex);
    else omnibox.removeAttribute("aria-activedescendant");
  }

  function navigateFromOmnibox(url) {
    if (typeof url !== "string" || url === "") return;
    state.omniboxDirty = false;
    omnibox.value = url;
    state.suggestions = [];
    state.suggestIndex = -1;
    hideOmniboxSuggestions();
    omnibox.blur();
    send({ cmd: "navigate", input: url });
  }

  omniboxSuggestions.addEventListener("mousedown", function (event) {
    // Keep focus on the omnibox so the click reaches the option before blur hides it.
    event.preventDefault();
  });

  omniboxSuggestions.addEventListener("mousemove", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    var option = target ? target.closest("[data-suggest-index]") : null;
    if (!option) return;
    var index = Number(option.getAttribute("data-suggest-index"));
    if (index !== state.suggestIndex) setSuggestionIndex(index);
  });

  omniboxSuggestions.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    var option = target ? target.closest("[data-suggest-index]") : null;
    if (!option) return;
    var item = state.suggestions[Number(option.getAttribute("data-suggest-index"))];
    if (item) navigateFromOmnibox(item.url);
  });

  omniboxForm.addEventListener("submit", function (event) {
    event.preventDefault();
    var input = omnibox.value.trim();
    state.omniboxDirty = false;
    hideOmniboxSuggestions();
    if (!input) {
      syncOmnibox();
      omnibox.select();
      return;
    }
    omnibox.value = input;
    omnibox.blur();
    send({ cmd: "navigate", input: input });
  });

  omnibox.addEventListener("input", function () {
    state.omniboxDirty = true;
    state.suggestIndex = -1;
    renderSuggestions();
  });

  omnibox.addEventListener("focus", function () {
    state.omniboxDirty = false;
    omnibox.select();
  });

  omnibox.addEventListener("mousedown", function () {
    mouseDownInOmnibox = true;
  });

  omnibox.addEventListener("mouseup", function (event) {
    if (!mouseDownInOmnibox) return;
    mouseDownInOmnibox = false;
    // Keep the select-all from the focus handler instead of collapsing the caret.
    event.preventDefault();
  });

  omnibox.addEventListener("blur", function () {
    mouseDownInOmnibox = false;
    hideOmniboxSuggestions();
    if (!state.omniboxDirty) return;
    state.omniboxDirty = false;
    syncOmnibox();
  });

  omnibox.addEventListener("keydown", function (event) {
    var mod = event.ctrlKey || event.metaKey;
    var lower = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (mod && !event.altKey && !event.shiftKey && lower === "k") {
      event.preventDefault();
      openPalette();
      return;
    }
    if (mod && !event.altKey && !event.shiftKey && lower === "f") {
      event.preventDefault();
      openFindBar();
      return;
    }
    if (mod || event.altKey) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (omniboxSuggestions.hidden) {
        if (!omnibox.value.trim()) return;
        state.suggestIndex = -1;
        renderSuggestions();
      }
      if (!state.suggestions.length) return;
      event.preventDefault();
      var current = state.suggestIndex;
      if (event.key === "ArrowDown") setSuggestionIndex(current < 0 ? 0 : current + 1);
      else setSuggestionIndex(current <= 0 ? state.suggestions.length - 1 : current - 1);
      return;
    }
    if (event.key === "Enter") {
      if (state.suggestions.length && state.suggestIndex >= 0) {
        var chosen = state.suggestions[state.suggestIndex];
        if (chosen) {
          event.preventDefault();
          navigateFromOmnibox(chosen.url);
        }
      }
      return;
    }
    if (event.key !== "Escape") return;
    event.preventDefault();
    if (!omniboxSuggestions.hidden) {
      hideOmniboxSuggestions();
      return;
    }
    state.omniboxDirty = false;
    syncOmnibox();
    omnibox.blur();
  });

  newTabButton.addEventListener("click", requestNewTab);
  backButton.addEventListener("click", function () { send({ cmd: "back" }); });
  forwardButton.addEventListener("click", function () { send({ cmd: "forward" }); });
  reloadButton.addEventListener("click", function () { send({ cmd: "reload" }); });
  themeButton.addEventListener("click", function () { send({ cmd: "cycle_theme" }); });
  readerButton.addEventListener("click", function () { send({ cmd: "reader_mode" }); });
  tabsEl.addEventListener("keydown", handleTabListKeydown);

  shieldsButton.addEventListener("click", function () { requestPanel("shields"); });
  downloadsButton.addEventListener("click", function () { requestPanel("downloads"); });
  libraryButton.addEventListener("click", function () { requestPanel("library"); });
  menuButton.addEventListener("click", function () { requestPanel("settings"); });

  // -------------------------------------------------------------------------
  // Panels
  // -------------------------------------------------------------------------

  function closePanel() {
    if (state.panel === "none") return;
    send({ cmd: "set_panel", panel: "none" });
  }

  function requestPanel(name) {
    if (state.panel === name) closePanel();
    else send({ cmd: "set_panel", panel: name });
  }

  function focusWithoutScroll(element) {
    if (!element) return;
    try {
      element.focus({ preventScroll: true });
    } catch (error) {
      element.focus();
    }
  }

  function firstDefined(values) {
    for (var i = 0; i < values.length; i += 1) {
      if (values[i] !== undefined && values[i] !== null && values[i] !== "") return values[i];
    }
    return undefined;
  }

  function toCount(value) {
    if (typeof value === "number" && isFinite(value) && value >= 0) return Math.floor(value);
    if (typeof value === "string" && value.trim() !== "" && isFinite(Number(value))) {
      return Math.max(0, Math.floor(Number(value)));
    }
    return null;
  }

  // Canonical snapshot shape is `shields: { host, level, blocked, lists, updated }`;
  // a few flat aliases are accepted so older/newer shells keep working.
  function readShields() {
    var snapshot = state.snapshot;
    var raw = snapshot.shields && typeof snapshot.shields === "object" ? snapshot.shields : {};
    var activeHost = hostFromUrl(state.activeUrl);
    var rawHost = firstDefined([raw.host, raw.site_host, raw.site, snapshot.shield_host]);
    var rawLevel = firstDefined([raw.level, raw.shield_level, raw.site_level, snapshot.shield_level]);
    var rawBlocked = firstDefined([raw.blocked, raw.blocked_total, raw.blocked_requests, raw.total_blocked, raw.blocked_count, snapshot.shield_blocked]);
    var rawLists = firstDefined([raw.lists, raw.list_count, raw.lists_count, snapshot.shield_lists]);
    var rawUpdated = firstDefined([raw.updated, raw.last_updated, raw.updated_at, raw.lists_updated, snapshot.shield_updated]);
    var level = typeof rawLevel === "string" ? rawLevel.toLowerCase() : "";
    if (SHIELD_LEVELS.indexOf(level) === -1) level = "standard";
    return {
      enabled: activeHost !== "",
      host: activeHost || (typeof rawHost === "string" ? rawHost : ""),
      level: level,
      blocked: toCount(rawBlocked),
      lists: toCount(rawLists),
      updated: rawUpdated,
      refreshing: raw.refreshing === true || snapshot.shields_refreshing === true
    };
  }

  function formatUpdated(value) {
    if (value === undefined || value === null || value === "") return t("shields_never", "Never");
    if (typeof value === "number" && isFinite(value) && value > 0) {
      var fromNumber = new Date(value > 1e12 ? value : value * 1000);
      return isNaN(fromNumber.getTime()) ? String(value) : fromNumber.toLocaleString();
    }
    if (typeof value === "string") {
      var trimmed = value.trim();
      if (trimmed === "") return t("shields_never", "Never");
      // ISO-like timestamps are formatted; free-form status text is shown as-is.
      if (/^\d{4}-\d{2}-\d{2}/.test(trimmed)) {
        var fromString = new Date(trimmed);
        if (!isNaN(fromString.getTime())) return fromString.toLocaleString();
      }
      return trimmed;
    }
    return t("shields_never", "Never");
  }

  function renderShieldsBadge() {
    if (!shieldsBadge) return;
    var info = readShields();
    var show = info.enabled && info.blocked !== null && info.blocked > 0;
    shieldsBadge.hidden = !show;
    shieldsBadge.textContent = show ? (info.blocked > 99 ? "99+" : String(info.blocked)) : "";
    shieldsButton.title = show ? t("toolbar_shields", "Shields") + " (" + info.blocked + ")" : t("toolbar_shields", "Shields");
  }

  function renderShields() {
    var info = readShields();
    var disabled = !info.enabled;
    renderShieldsBadge();
    shieldsNoSite.hidden = !disabled;
    shieldsHost.textContent = info.host || "\u2014";
    shieldsHost.title = info.host || "";
    shieldsLevelValue.textContent = t("shields_level_" + info.level, SHIELD_LEVEL_FALLBACK[info.level]);
    shieldsBlocked.textContent = info.blocked === null ? "\u2014" : String(info.blocked);
    shieldsLists.textContent = info.lists === null ? "\u2014" : String(info.lists);
    shieldsUpdated.textContent = formatUpdated(info.updated);
    shieldsLevelDesc.textContent = t("shields_level_" + info.level + "_desc", SHIELD_DESC_FALLBACK[info.level]);
    shieldLevelButtons.forEach(function (button) {
      var active = button.getAttribute("data-shield-level") === info.level;
      button.disabled = disabled;
      button.setAttribute("aria-pressed", active ? "true" : "false");
      button.classList.toggle("is-active", active);
    });
    shieldsRefreshButton.disabled = disabled || info.refreshing;
    shieldsRefreshButton.textContent = info.refreshing
      ? t("shields_refreshing", "Refreshing lists...")
      : t("shields_refresh", "Refresh lists");
    if (shieldsZapButton) shieldsZapButton.disabled = disabled;
  }

  function normalizeMods(raw) {
    if (!Array.isArray(raw)) return [];
    return raw.filter(function (item) {
      return item && typeof item === "object" && typeof item.id === "string" && item.id !== "";
    }).map(function (item) {
      return {
        id: item.id,
        name: typeof item.name === "string" && item.name !== "" ? item.name : item.id,
        description: typeof item.description === "string" ? item.description : "",
        enabled: item.enabled !== false
      };
    });
  }

  function buildModRow(mod) {
    var row = el("label", "setting-row mod-row");
    row.setAttribute("data-focus", "mod-" + mod.id);
    var copy = el("span", "setting-copy");
    copy.appendChild(el("span", "setting-label", mod.name));
    if (mod.description) copy.appendChild(el("span", "setting-desc", mod.description));
    row.appendChild(copy);
    var input = document.createElement("input");
    input.type = "checkbox";
    input.className = "switch-input";
    input.setAttribute("role", "switch");
    input.setAttribute("data-mod-id", mod.id);
    input.setAttribute("aria-label", mod.name);
    input.checked = mod.enabled === true;
    row.appendChild(input);
    return row;
  }

  function renderMods() {
    if (!modsList) return;
    var mods = state.mods;
    if (!mods.length) {
      var emptySig = state.stringsRev + "\nempty";
      if (modsList.__fulgensSig === emptySig) return;
      modsList.__fulgensSig = emptySig;
      while (modsList.firstChild) modsList.removeChild(modsList.firstChild);
      modsList.appendChild(el("p", "hint", t("mods_empty", "No mods available.")));
      return;
    }
    renderList(modsList, mods, buildModRow);
  }

  function renderList(container, items, build) {
    var sig = state.stringsRev + "\n" + JSON.stringify(items);
    if (container.__fulgensSig === sig) return;
    container.__fulgensSig = sig;
    var active = document.activeElement;
    var focusKey = active && container.contains(active) ? active.getAttribute("data-focus") : null;
    var fragment = document.createDocumentFragment();
    items.forEach(function (item, index) {
      var node = build(item, index);
      if (node) fragment.appendChild(node);
    });
    while (container.firstChild) container.removeChild(container.firstChild);
    container.appendChild(fragment);
    if (!focusKey) return;
    var restored = container.querySelector('[data-focus="' + focusKey + '"]');
    if (!restored) {
      var rowMatch = /^([a-z]+-\d+)-/.exec(focusKey);
      if (rowMatch) restored = container.querySelector('[data-focus^="' + rowMatch[1] + '-"]');
    }
    if (restored && !restored.disabled) restored.focus();
  }

  function buildDownloadItem(item, index) {
    var stateName = DOWNLOAD_STATES.indexOf(item.state) === -1 ? "unknown" : item.state;
    var label = stateName === "unknown"
      ? (item.state || DOWNLOAD_STATE_FALLBACK.failed)
      : t("downloads_state_" + stateName, DOWNLOAD_STATE_FALLBACK[stateName]);
    var row = el("article", "item download-item");
    row.setAttribute("data-state", stateName);

    var head = el("div", "item-head");
    var main = el("div", "item-main");
    var titleText = item.file_name || fileNameFromUrl(item.url) || t("downloads_untitled", "Download");
    var title = el("div", "item-title", titleText);
    title.title = titleText;
    main.appendChild(title);
    if (item.url) {
      var sub = el("div", "item-sub", item.url);
      sub.title = item.url;
      main.appendChild(sub);
    }
    head.appendChild(main);
    var badge = el("span", "badge", label);
    badge.setAttribute("data-state", stateName);
    head.appendChild(badge);
    row.appendChild(head);

    var progress = document.createElement("progress");
    progress.className = "progress";
    progress.max = 100;
    var known = item.total > 0;
    if (stateName === "completed") {
      progress.value = 100;
    } else if (known) {
      progress.value = Math.min(100, Math.max(0, (item.downloaded / item.total) * 100));
    } else if (stateName === "running" || stateName === "queued") {
      // No value attribute: native indeterminate progress.
    } else {
      progress.value = 0;
    }
    progress.setAttribute("aria-label", t("downloads_progress", "Download progress"));
    row.appendChild(progress);

    var meta = el("div", "item-meta");
    var sizeText;
    if (known) sizeText = formatBytes(item.downloaded) + " / " + formatBytes(item.total);
    else if (item.downloaded > 0) sizeText = formatBytes(item.downloaded);
    else sizeText = "\u2014";
    meta.appendChild(el("span", "meta-size", sizeText));
    if (stateName === "running" || stateName === "paused") {
      if (item.bytes_per_sec > 0) {
        meta.appendChild(el("span", "meta-speed", formatBytes(item.bytes_per_sec) + "/s"));
      }
      if (stateName === "running" && item.total > 0 && item.downloaded < item.total && item.bytes_per_sec > 0) {
        var remaining = Math.ceil((item.total - item.downloaded) / item.bytes_per_sec);
        if (isFinite(remaining) && remaining > 0) {
          meta.appendChild(el("span", "meta-eta", t("downloads_eta", "ETA") + " " + formatEta(remaining)));
        }
      }
      if (item.connections > 0) {
        meta.appendChild(el("span", "meta-connections", t("downloads_connections", "Connections") + " " + item.connections));
      }
    }
    row.appendChild(meta);

    if (item.error) row.appendChild(el("p", "item-error", item.error));

    var actions = el("div", "item-actions");
    var addAction = function (action, labelKey, fallback) {
      var button = el("button", "btn btn-small", t(labelKey, fallback));
      button.type = "button";
      button.setAttribute("data-download-action", action);
      button.setAttribute("data-index", String(index));
      button.setAttribute("data-focus", "download-" + index + "-" + action);
      actions.appendChild(button);
    };
    if (item.url) {
      var copyLabel = t("downloads_copy_url", "Copy URL");
      var copyButton = el("button", "btn btn-small", copyLabel);
      copyButton.type = "button";
      copyButton.setAttribute("aria-label", copyLabel);
      copyButton.setAttribute("data-download-copy", "url");
      copyButton.setAttribute("data-index", String(index));
      copyButton.setAttribute("data-focus", "download-" + index + "-copy");
      actions.appendChild(copyButton);
    }
    if (stateName === "running" || stateName === "queued") addAction("pause", "downloads_pause", "Pause");
    if (stateName === "paused") addAction("resume", "downloads_resume", "Resume");
    if (stateName === "running" || stateName === "queued" || stateName === "paused") addAction("cancel", "downloads_cancel", "Cancel");
    if (stateName === "completed" || stateName === "failed" || stateName === "canceled" || stateName === "unknown") {
      addAction("remove", "downloads_remove", "Remove");
    }
    row.appendChild(actions);
    return row;
  }

  function renderDownloads() {
    var empty = state.downloads.length === 0;
    downloadsEmpty.hidden = !empty;
    downloadsList.hidden = empty;
    renderList(downloadsList, state.downloads, buildDownloadItem);
  }

  function canBookmarkActivePage() {
    return state.activeId !== null && state.activeUrl !== "" && state.activeUrl !== START_URL;
  }

  function bookmarkActivePage() {
    if (!canBookmarkActivePage()) return;
    send({
      cmd: "toggle_bookmark",
      url: state.activeUrl,
      title: state.activeTitle || t("untitled", "Untitled")
    });
  }

  function makeListButton(label, action, kind, index) {
    var button = el("button", "btn btn-small", label);
    button.type = "button";
    button.setAttribute("data-lib-action", action);
    button.setAttribute("data-index", String(index));
    button.setAttribute("data-focus", "lib-" + kind + "-" + action + "-" + index);
    return button;
  }

  function buildLinkItem(item, index, kind) {
    var row = el("article", "item link-item");
    var main = el("div", "item-main");
    var titleText = item.title || item.url;
    var title = el("div", "item-title", titleText);
    title.title = titleText;
    main.appendChild(title);
    var sub = el("div", "item-sub", item.url);
    sub.title = item.url;
    main.appendChild(sub);
    row.appendChild(main);

    var actions = el("div", "item-actions");
    actions.appendChild(makeListButton(
      t("library_open", "Open"),
      kind === "bookmark" ? "open-bookmark" : "open-history",
      kind,
      index
    ));
    if (kind === "bookmark") {
      actions.appendChild(makeListButton(t("library_remove", "Remove"), "remove-bookmark", kind, index));
    }
    row.appendChild(actions);
    return row;
  }

  function setLibraryTab(tab) {
    if (tab !== "bookmarks" && tab !== "history") return;
    if (state.libraryTab === tab) return;
    state.libraryTab = tab;
    if (state.panel === "library") renderLibrary();
  }

  function toggleLibrary(tab) {
    if (state.panel === "library" && state.libraryTab === tab) {
      closePanel();
      return;
    }
    if (state.libraryTab !== tab) {
      state.libraryTab = tab;
      if (state.panel === "library") renderLibrary();
    }
    send({ cmd: "set_panel", panel: "library" });
  }

  function renderLibrary() {
    libraryTabButtons.forEach(function (button) {
      var active = button.getAttribute("data-library-tab") === state.libraryTab;
      button.setAttribute("aria-selected", active ? "true" : "false");
      button.tabIndex = active ? 0 : -1;
      button.classList.toggle("is-active", active);
    });
    bookmarksPanel.hidden = state.libraryTab !== "bookmarks";
    historyPanel.hidden = state.libraryTab !== "history";

    var hasPage = state.activeId !== null && state.activeUrl !== "";
    var canBookmark = canBookmarkActivePage();
    var bookmarked = canBookmark && state.bookmarks.some(function (item) {
      return item.url === state.activeUrl;
    });
    currentTitleEl.textContent = hasPage
      ? (state.activeTitle || state.activeUrl)
      : t("library_no_page", "No active page");
    currentTitleEl.title = currentTitleEl.textContent;
    currentUrlEl.textContent = hasPage ? state.activeUrl : "";
    currentUrlEl.title = hasPage ? state.activeUrl : "";
    currentUrlEl.hidden = !hasPage;
    bookmarkToggle.disabled = !canBookmark;
    bookmarkToggle.setAttribute("aria-pressed", bookmarked ? "true" : "false");
    bookmarkToggle.classList.toggle("is-active", bookmarked);
    bookmarkToggle.textContent = bookmarked
      ? t("library_bookmarked", "Bookmarked")
      : t("library_bookmark_page", "Bookmark this page");

    bookmarksEmpty.hidden = state.bookmarks.length > 0;
    bookmarksList.hidden = state.bookmarks.length === 0;
    renderList(bookmarksList, state.bookmarks, function (item, index) {
      return buildLinkItem(item, index, "bookmark");
    });

    historyEmpty.hidden = state.history.length > 0;
    historyList.hidden = state.history.length === 0;
    historyClearButton.disabled = state.history.length === 0;
    renderList(historyList, state.history, function (item, index) {
      return buildLinkItem(item, index, "history");
    });
  }

  function resetClearConfirm() {
    if (clearConfirmTimer !== null) {
      window.clearTimeout(clearConfirmTimer);
      clearConfirmTimer = null;
    }
    state.clearConfirm = false;
    clearDataButton.classList.remove("is-confirming");
    clearDataButton.textContent = t("settings_clear_data", "Clear browsing data");
  }

  function startClearConfirm() {
    state.clearConfirm = true;
    clearDataButton.classList.add("is-confirming");
    clearDataButton.textContent = t("settings_clear_confirm", "Click again to confirm");
    if (clearConfirmTimer !== null) window.clearTimeout(clearConfirmTimer);
    clearConfirmTimer = window.setTimeout(resetClearConfirm, 3000);
  }

  function handleClearData() {
    if (!state.clearConfirm) {
      startClearConfirm();
      return;
    }
    resetClearConfirm();
    send({ cmd: "clear_data" });
  }

  // Palette entry point: route to Settings and arm the two-step confirm, never clear silently.
  function openClearDataConfirm() {
    if (state.panel === "settings") {
      startClearConfirm();
      focusWithoutScroll(clearDataButton);
      return;
    }
    state.pendingClearConfirm = true;
    send({ cmd: "set_panel", panel: "settings" });
  }

  function handleSettingsAction(action) {
    if (action === "print") {
      send({ cmd: "print" });
    } else if (action === "devtools") {
      send({ cmd: "devtools" });
    } else if (action === "sleep_tab") {
      if (state.activeId === null) return;
      send({ cmd: "sleep_tab" });
    } else if (action === "close_tab") {
      if (state.activeId === null) return;
      send({ cmd: "close_tab", id: state.activeId });
    } else if (action === "clear_data") {
      handleClearData();
    }
  }

  function applyLayoutClasses() {
    document.body.classList.toggle("vertical-tabs", state.verticalTabs === true);
    document.body.classList.toggle("split-view", state.splitView === true);
  }

  function setVerticalTabs(enabled) {
    state.verticalTabs = enabled === true;
    applyLayoutClasses();
    if (state.panel === "settings") renderSettings();
    send({ cmd: "set_vertical_tabs", enabled: state.verticalTabs });
  }

  function setSplitView(enabled) {
    state.splitView = enabled === true;
    applyLayoutClasses();
    if (state.panel === "settings") renderSettings();
    send({ cmd: "set_split_view", enabled: state.splitView });
  }

  function renderSettings() {
    var hasTab = state.activeId !== null;
    var theme = state.snapshot.theme;
    themeButtons.forEach(function (button) {
      var active = button.getAttribute("data-theme") === theme;
      button.setAttribute("aria-pressed", active ? "true" : "false");
      button.classList.toggle("is-active", active);
    });
    densityButtons.forEach(function (button) {
      var active = button.getAttribute("data-density") === state.density;
      button.setAttribute("aria-pressed", active ? "true" : "false");
      button.classList.toggle("is-active", active);
    });
    tabStyleButtons.forEach(function (button) {
      var active = button.getAttribute("data-tab-style") === state.tabStyle;
      button.setAttribute("aria-pressed", active ? "true" : "false");
      button.classList.toggle("is-active", active);
    });
    if (document.activeElement !== uiScaleInput) {
      uiScaleInput.value = String(state.uiScale);
    }
    if (document.activeElement !== accentInput) {
      accentInput.value = state.accent || "#f26b2e";
    }
    accentReset.disabled = !state.accent;
    monochromeIconsToggle.checked = state.monochromeIcons === true;
    reduceMotionToggle.checked = state.reduceMotion === true;
    settingsNeedsTab.forEach(function (button) {
      button.disabled = !hasTab;
    });
    httpsOnlyToggle.checked = state.httpsOnly !== false;
    if (document.activeElement !== speedLimitInput) {
      speedLimitInput.value = String(state.speedLimitKbps);
    }
    verticalTabsToggle.checked = state.verticalTabs === true;
    splitViewToggle.checked = state.splitView === true;
    var version = state.snapshot.version;
    var text = typeof version === "string" || typeof version === "number" ? String(version).trim() : "";
    settingsVersion.textContent = text;
    settingsVersion.hidden = text === "";
    renderMods();
  }

  function renderPanel(name) {
    if (name === "shields") renderShields();
    else if (name === "downloads") renderDownloads();
    else if (name === "library") renderLibrary();
    else if (name === "settings") renderSettings();
  }

  function reconcilePanel() {
    var previousPanel = state.panel;
    var raw = state.snapshot.panel;
    var next = PANELS.indexOf(raw) === -1 ? "none" : raw;
    state.panel = next;

    var previousSection = previousPanel !== "none" ? panelSections[previousPanel] : null;
    var active = document.activeElement;
    var focusWasInPanel = Boolean(previousSection && active && previousSection.contains(active));

    document.documentElement.classList.toggle("panel-open", next !== "none");
    PANELS.forEach(function (name) {
      var section = panelSections[name];
      var trigger = panelTriggers[name];
      var open = name === next;
      if (section) section.hidden = !open;
      if (trigger) {
        trigger.setAttribute("aria-expanded", open ? "true" : "false");
        trigger.classList.toggle("is-active", open);
      }
    });

    if (next === "none") {
      state.pendingClearConfirm = false;
      if (state.clearConfirm) resetClearConfirm();
      if (previousPanel !== "none" && focusWasInPanel) {
        var closedTrigger = panelTriggers[previousPanel];
        if (closedTrigger) closedTrigger.focus();
      }
      return;
    }

    if (next !== "settings") {
      state.pendingClearConfirm = false;
      if (state.clearConfirm) resetClearConfirm();
    }
    renderPanel(next);

    if (next !== previousPanel) {
      if (next === "downloads") {
        downloadUrlInput.focus();
        downloadUrlInput.select();
      } else {
        focusWithoutScroll(panelSections[next]);
      }
    }
    if (next === "settings" && state.pendingClearConfirm) {
      state.pendingClearConfirm = false;
      startClearConfirm();
      focusWithoutScroll(clearDataButton);
    }
  }

  Array.prototype.forEach.call(document.querySelectorAll("[data-close-panel]"), function (button) {
    button.addEventListener("click", closePanel);
  });

  panelSections.shields.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    if (!target) return;
    var levelButton = target.closest("[data-shield-level]");
    if (levelButton) {
      if (levelButton.disabled) return;
      var info = readShields();
      if (!info.enabled || !info.host) return;
      send({
        cmd: "set_shield_level",
        host: info.host,
        level: levelButton.getAttribute("data-shield-level")
      });
      return;
    }
    var refreshButton = target.closest("#shields-refresh");
    if (refreshButton) {
      if (refreshButton.disabled) return;
      send({ cmd: "refresh_shields" });
      return;
    }
    var zapButton = target.closest("#shields-zap");
    if (zapButton) {
      if (zapButton.disabled) return;
      send({ cmd: "start_zapper" });
    }
  });

  downloadAddForm.addEventListener("submit", function (event) {
    event.preventDefault();
    var url = downloadUrlInput.value.trim();
    if (!url) {
      downloadUrlInput.focus();
      return;
    }
    var connections = parseInt(downloadConnectionsSelect.value, 10) || 8;
    send({ cmd: "download_add", url: url, connections: connections });
    downloadUrlInput.value = "";
    downloadUrlInput.focus();
  });

  downloadPasteButton.addEventListener("click", function () {
    var focusForManualPaste = function () {
      downloadUrlInput.focus();
      downloadUrlInput.select();
    };
    var applyClipboard = function (text) {
      var value = typeof text === "string" ? text.trim() : "";
      if (/^https?:\/\//i.test(value)) downloadUrlInput.value = value;
      focusForManualPaste();
    };
    try {
      if (navigator.clipboard && typeof navigator.clipboard.readText === "function") {
        navigator.clipboard.readText().then(applyClipboard, focusForManualPaste);
        return;
      }
    } catch (error) {
      // Clipboard reads can throw synchronously when permission is denied.
    }
    focusForManualPaste();
  });

  downloadsOpenFolder.addEventListener("click", function () {
    send({ cmd: "open_downloads_dir" });
  });

  downloadsList.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    if (!target) return;
    var copyButton = target.closest("[data-download-copy]");
    if (copyButton) {
      var copyItem = state.downloads[Number(copyButton.getAttribute("data-index"))];
      if (copyItem && copyItem.url) copyText(copyItem.url);
      return;
    }
    var button = target.closest("[data-download-action]");
    if (!button || button.disabled) return;
    var index = Number(button.getAttribute("data-index"));
    var item = state.downloads[index];
    if (!item) return;
    send({
      cmd: "download_action",
      id: item.id,
      action: button.getAttribute("data-download-action")
    });
  });

  panelSections.library.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    if (!target) return;
    var tabButton = target.closest("[data-library-tab]");
    if (tabButton) {
      setLibraryTab(tabButton.getAttribute("data-library-tab"));
      return;
    }
    var toggle = target.closest("#bookmark-toggle");
    if (toggle) {
      if (toggle.disabled) return;
      bookmarkActivePage();
      return;
    }
    var clearButton = target.closest("#history-clear");
    if (clearButton) {
      if (clearButton.disabled) return;
      send({ cmd: "clear_history" });
      return;
    }
    var actionButton = target.closest("[data-lib-action]");
    if (!actionButton || actionButton.disabled) return;
    var action = actionButton.getAttribute("data-lib-action");
    var index = Number(actionButton.getAttribute("data-index"));
    if (action === "open-bookmark" || action === "open-history") {
      var list = action === "open-bookmark" ? state.bookmarks : state.history;
      var item = list[index];
      if (item) send({ cmd: "navigate", input: item.url });
    } else if (action === "remove-bookmark") {
      var bookmark = state.bookmarks[index];
      if (bookmark) send({ cmd: "remove_bookmark", url: bookmark.url });
    }
  });

  libraryTabsEl.addEventListener("keydown", function (event) {
    var key = event.key;
    if (key !== "ArrowLeft" && key !== "ArrowRight" && key !== "Home" && key !== "End") return;
    event.preventDefault();
    var next = key === "Home"
      ? "bookmarks"
      : (key === "End"
        ? "history"
        : (state.libraryTab === "bookmarks" ? "history" : "bookmarks"));
    setLibraryTab(next);
    libraryTabButtons.forEach(function (button) {
      if (button.getAttribute("data-library-tab") === next) button.focus();
    });
  });

  httpsOnlyToggle.addEventListener("change", function () {
    var enabled = httpsOnlyToggle.checked === true;
    state.httpsOnly = enabled;
    send({ cmd: "set_https_only", enabled: enabled });
  });

  speedLimitInput.addEventListener("change", function () {
    var value = Math.max(0, Math.min(1048576, parseInt(speedLimitInput.value, 10) || 0));
    state.speedLimitKbps = value;
    speedLimitInput.value = String(value);
    send({ cmd: "set_speed_limit", kbps: value });
  });

  verticalTabsToggle.addEventListener("change", function () {
    setVerticalTabs(verticalTabsToggle.checked === true);
  });

  splitViewToggle.addEventListener("change", function () {
    setSplitView(splitViewToggle.checked === true);
  });

  uiScaleInput.addEventListener("change", function () {
    var value = Math.round(parseInt(uiScaleInput.value, 10));
    if (!isFinite(value) || isNaN(value)) value = state.uiScale;
    value = Math.max(90, Math.min(150, value));
    state.uiScale = value;
    uiScaleInput.value = String(value);
    applyAppearance();
    send({ cmd: "set_ui_scale", scale: value });
  });

  accentInput.addEventListener("change", function () {
    var value = String(accentInput.value || "").trim();
    if (!/^#[0-9a-fA-F]{6}$/.test(value)) return;
    state.accent = value.toUpperCase();
    accentReset.disabled = false;
    send({ cmd: "set_accent", accent: state.accent });
  });

  monochromeIconsToggle.addEventListener("change", function () {
    state.monochromeIcons = monochromeIconsToggle.checked === true;
    applyAppearance();
    send({ cmd: "set_monochrome_icons", enabled: state.monochromeIcons });
  });

  reduceMotionToggle.addEventListener("change", function () {
    state.reduceMotion = reduceMotionToggle.checked === true;
    applyAppearance();
    send({ cmd: "set_reduce_motion", enabled: state.reduceMotion });
  });

  if (modsList) {
    modsList.addEventListener("change", function (event) {
      var target = event.target;
      if (!(target instanceof HTMLInputElement)) return;
      var id = target.getAttribute("data-mod-id");
      if (!id) return;
      var enabled = target.checked === true;
      state.mods.forEach(function (item) {
        if (item.id === id) item.enabled = enabled;
      });
      send({ cmd: "set_mod_enabled", id: id, enabled: enabled });
    });
  }

  panelSections.settings.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    if (!target) return;
    var themeButtonEl = target.closest("button[data-theme]");
    if (themeButtonEl) {
      send({ cmd: "set_theme", theme: themeButtonEl.getAttribute("data-theme") });
      return;
    }
    var densityButtonEl = target.closest("button[data-density]");
    if (densityButtonEl) {
      send({ cmd: "set_density", density: densityButtonEl.getAttribute("data-density") });
      return;
    }
    var tabStyleButtonEl = target.closest("button[data-tab-style]");
    if (tabStyleButtonEl) {
      send({ cmd: "set_tab_style", style: tabStyleButtonEl.getAttribute("data-tab-style") });
      return;
    }
    var accentResetEl = target.closest("#accent-reset");
    if (accentResetEl) {
      if (accentResetEl.disabled) return;
      send({ cmd: "set_accent", accent: "" });
      return;
    }
    var zoomButton = target.closest("[data-zoom]");
    if (zoomButton) {
      if (zoomButton.disabled) return;
      send({ cmd: "zoom", action: zoomButton.getAttribute("data-zoom") });
      return;
    }
    var actionButton = target.closest("[data-settings-action]");
    if (!actionButton || actionButton.disabled) return;
    handleSettingsAction(actionButton.getAttribute("data-settings-action"));
  });

  // -------------------------------------------------------------------------
  // Find bar
  // -------------------------------------------------------------------------

  function submitFind(forward) {
    send({ cmd: "find_in_page", text: findInput.value, forward: forward !== false });
  }

  function openFindBar(returnTo) {
    hideOmniboxSuggestions();
    if (state.paletteOpen) closePalette(false);
    if (!state.findOpen) {
      var active = document.activeElement;
      if (returnTo instanceof HTMLElement) state.findReturnFocus = returnTo;
      else if (active instanceof HTMLElement && !palette.contains(active)) state.findReturnFocus = active;
      else state.findReturnFocus = null;
      state.findOpen = true;
      findBar.hidden = false;
    }
    findInput.focus();
    findInput.select();
  }

  function closeFindBar(restoreFocus) {
    if (!state.findOpen) return;
    var hadFocus = findBar.contains(document.activeElement);
    var target = state.findReturnFocus;
    state.findOpen = false;
    state.findReturnFocus = null;
    findBar.hidden = true;
    if (!restoreFocus || !hadFocus) return;
    if (canRestoreFocus(target)) {
      focusWithoutScroll(target);
    } else if (state.activeId !== null) {
      focusActiveTab();
    } else {
      focusOmnibox();
    }
  }

  findInput.addEventListener("keydown", function (event) {
    var mod = event.ctrlKey || event.metaKey;
    var lower = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (mod && !event.altKey && !event.shiftKey && lower === "f") {
      event.preventDefault();
      findInput.select();
      return;
    }
    if (mod && !event.altKey && !event.shiftKey && lower === "k") {
      event.preventDefault();
      openPalette();
      return;
    }
    if (mod || event.altKey) return;
    if (event.key === "Enter") {
      event.preventDefault();
      submitFind(!event.shiftKey);
    } else if (event.key === "Escape") {
      event.preventDefault();
      closeFindBar(true);
    }
  });

  findPrev.addEventListener("click", function () { submitFind(false); });
  findNext.addEventListener("click", function () { submitFind(true); });
  findClose.addEventListener("click", function () { closeFindBar(true); });

  // -------------------------------------------------------------------------
  // Command palette
  // -------------------------------------------------------------------------

  function currentTabs() {
    var raw = state.snapshot && Array.isArray(state.snapshot.tabs) ? state.snapshot.tabs : [];
    return raw.filter(function (tab) {
      return tab && typeof tab === "object" && typeof tab.id === "number" && isFinite(tab.id);
    });
  }

  function paletteActions() {
    var closedTop = state.closed.length ? state.closed[0] : null;
    var reopenHint = closedTop ? (closedTop.title || hostFromUrl(closedTop.url) || closedTop.url) : "";
    return [
      { key: "new_tab", label: t("palette_action_new_tab", "New tab"), run: function () { requestNewTab(); } },
      { key: "close_tab", label: t("palette_action_close_tab", "Close tab"), run: function () { if (state.activeId !== null) closeTab(state.activeId); } },
      { key: "reopen_tab", label: t("palette_action_reopen_tab", "Reopen closed tab"), hint: reopenHint, run: function () { send({ cmd: "reopen_tab" }); } },
      { key: "reload", label: t("palette_action_reload", "Reload page"), run: function () { send({ cmd: "reload" }); } },
      { key: "back", label: t("palette_action_back", "Go back"), run: function () { send({ cmd: "back" }); } },
      { key: "forward", label: t("palette_action_forward", "Go forward"), run: function () { send({ cmd: "forward" }); } },
      { key: "sleep_tab", label: t("palette_action_sleep_tab", "Sleep this tab"), run: function () { if (state.activeId !== null) send({ cmd: "sleep_tab" }); } },
      { key: "find", label: t("palette_action_find", "Find in page"), run: function (returnFocus) { openFindBar(returnFocus); } },
      { key: "bookmark", label: t("palette_action_bookmark", "Bookmark this page"), run: function () { bookmarkActivePage(); } },
      { key: "reader", label: t("palette_action_reader", "Toggle reader mode"), run: function () { send({ cmd: "reader_mode" }); } },
      { key: "shields", label: t("palette_action_shields", "Open Shields"), run: function () { send({ cmd: "set_panel", panel: "shields" }); } },
      { key: "downloads", label: t("palette_action_downloads", "Open Downloads"), run: function () { send({ cmd: "set_panel", panel: "downloads" }); } },
      { key: "library", label: t("palette_action_library", "Open Library"), run: function () { send({ cmd: "set_panel", panel: "library" }); } },
      { key: "settings", label: t("palette_action_settings", "Open Settings"), run: function () { send({ cmd: "set_panel", panel: "settings" }); } },
      { key: "theme", label: t("palette_action_theme", "Cycle theme"), run: function () { send({ cmd: "cycle_theme" }); } },
      { key: "vertical_tabs", label: t("palette_action_vertical_tabs", "Toggle vertical tabs"), run: function () { setVerticalTabs(!state.verticalTabs); } },
      { key: "split_view", label: t("palette_action_split_view", "Toggle split view"), run: function () { setSplitView(!state.splitView); } },
      { key: "zoom_in", label: t("palette_action_zoom_in", "Zoom in"), run: function () { send({ cmd: "zoom", action: "in" }); } },
      { key: "zoom_out", label: t("palette_action_zoom_out", "Zoom out"), run: function () { send({ cmd: "zoom", action: "out" }); } },
      { key: "zoom_reset", label: t("palette_action_zoom_reset", "Reset zoom"), run: function () { send({ cmd: "zoom", action: "reset" }); } },
      { key: "print", label: t("palette_action_print", "Print page"), run: function () { send({ cmd: "print" }); } },
      { key: "devtools", label: t("palette_action_devtools", "Open developer tools"), run: function () { send({ cmd: "devtools" }); } },
      { key: "clear_data", label: t("palette_action_clear_data", "Clear browsing data"), run: function () { openClearDataConfirm(); } }
    ];
  }

  function buildPaletteItems(query) {
    var q = typeof query === "string" ? query.trim() : "";
    var items = [];
    paletteActions().forEach(function (action) {
      if (matchesQuery(action.label, q)) {
        items.push({ group: "actions", label: action.label, hint: action.hint || "", run: action.run });
      }
    });
    currentTabs().forEach(function (tab) {
      var url = typeof tab.url === "string" ? tab.url : "";
      var title = typeof tab.title === "string" && tab.title !== "" ? tab.title : t("untitled", "Untitled");
      var host = hostFromUrl(url);
      if (q && !matchesQuery(title, q) && !matchesQuery(url, q) && !(host !== "" && matchesQuery(host, q))) return;
      var id = tab.id;
      items.push({
        group: "tabs",
        label: title,
        hint: host || url,
        run: function () { activateTabFromList(id); }
      });
    });
    if (q) {
      var pageCount = 0;
      mergeLinkEntries(state.bookmarks, state.history).forEach(function (item) {
        if (pageCount >= 8) return;
        if (!matchesQuery(item.title, q) && !matchesQuery(item.url, q)) return;
        pageCount += 1;
        items.push({
          group: "pages",
          label: item.title || hostFromUrl(item.url) || item.url,
          hint: item.url,
          run: function () { send({ cmd: "navigate", input: item.url }); }
        });
      });
    }
    return items;
  }

  function syncPaletteActive(scroll) {
    var options = paletteList.querySelectorAll("[data-palette-index]");
    Array.prototype.forEach.call(options, function (option) {
      var active = Number(option.getAttribute("data-palette-index")) === state.paletteActive;
      option.setAttribute("aria-selected", active ? "true" : "false");
      option.classList.toggle("is-active", active);
    });
    if (state.paletteActive < 0 || !state.paletteItems.length) {
      paletteInput.removeAttribute("aria-activedescendant");
      return;
    }
    var id = "palette-option-" + state.paletteActive;
    paletteInput.setAttribute("aria-activedescendant", id);
    if (scroll === false) return;
    var activeEl = byId(id);
    if (activeEl && typeof activeEl.scrollIntoView === "function") {
      activeEl.scrollIntoView({ block: "nearest" });
    }
  }

  function renderPalette() {
    var items = buildPaletteItems(state.paletteQuery);
    state.paletteItems = items;
    if (state.paletteActive >= items.length) state.paletteActive = items.length ? items.length - 1 : -1;
    if (state.paletteActive < 0 && items.length) state.paletteActive = 0;
    while (paletteList.firstChild) paletteList.removeChild(paletteList.firstChild);
    paletteEmpty.hidden = items.length > 0;
    paletteList.hidden = items.length === 0;
    paletteInput.setAttribute("aria-expanded", items.length ? "true" : "false");
    if (!items.length) {
      paletteInput.removeAttribute("aria-activedescendant");
      return;
    }
    var groups = [
      { key: "actions", label: t("palette_group_actions", "Actions") },
      { key: "tabs", label: t("palette_group_tabs", "Tabs") },
      { key: "pages", label: t("palette_group_pages", "Bookmarks and history") }
    ];
    var fragment = document.createDocumentFragment();
    groups.forEach(function (group) {
      var groupEntries = [];
      items.forEach(function (item, index) {
        if (item.group === group.key) groupEntries.push({ item: item, index: index });
      });
      if (!groupEntries.length) return;
      var groupEl = el("div", "palette-group");
      groupEl.setAttribute("role", "group");
      var titleId = "palette-group-" + group.key;
      groupEl.setAttribute("aria-labelledby", titleId);
      var titleEl = el("div", "palette-group-title", group.label);
      titleEl.id = titleId;
      groupEl.appendChild(titleEl);
      groupEntries.forEach(function (entry) {
        var option = el("div", "palette-option");
        option.id = "palette-option-" + entry.index;
        option.setAttribute("role", "option");
        option.setAttribute("data-palette-index", String(entry.index));
        option.setAttribute("aria-selected", "false");
        option.appendChild(el("span", "palette-option-label", entry.item.label));
        if (entry.item.hint) {
          var hint = el("span", "palette-option-hint", entry.item.hint);
          hint.title = entry.item.hint;
          option.appendChild(hint);
        }
        groupEl.appendChild(option);
      });
      fragment.appendChild(groupEl);
    });
    paletteList.appendChild(fragment);
    syncPaletteActive(true);
  }

  function openPalette() {
    if (state.paletteOpen) return;
    hideOmniboxSuggestions();
    if (state.findOpen) closeFindBar(false);
    var active = document.activeElement;
    state.paletteReturnFocus = active instanceof HTMLElement ? active : null;
    state.paletteOpen = true;
    state.paletteQuery = "";
    state.paletteActive = 0;
    paletteInput.value = "";
    palette.hidden = false;
    renderPalette();
    paletteInput.focus();
    paletteInput.select();
  }

  function closePalette(restoreFocus) {
    if (!state.paletteOpen) return;
    var target = state.paletteReturnFocus;
    state.paletteOpen = false;
    state.paletteItems = [];
    state.paletteReturnFocus = null;
    palette.hidden = true;
    while (paletteList.firstChild) paletteList.removeChild(paletteList.firstChild);
    if (!restoreFocus) return;
    if (canRestoreFocus(target)) {
      focusWithoutScroll(target);
    } else if (state.activeId !== null) {
      focusActiveTab();
    } else {
      focusOmnibox();
    }
  }

  function runPaletteItem(index) {
    var item = state.paletteItems[index];
    if (!item) return;
    var returnFocus = state.paletteReturnFocus;
    closePalette(false);
    if (typeof item.run === "function") item.run(returnFocus);
  }

  function movePaletteActive(step) {
    var count = state.paletteItems.length;
    if (!count) return;
    var next = state.paletteActive + step;
    if (next < 0) next = count - 1;
    if (next >= count) next = 0;
    state.paletteActive = next;
    syncPaletteActive(true);
  }

  paletteInput.addEventListener("input", function () {
    state.paletteQuery = paletteInput.value;
    state.paletteActive = 0;
    renderPalette();
  });

  paletteInput.addEventListener("keydown", function (event) {
    var mod = event.ctrlKey || event.metaKey;
    var lower = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (mod && !event.altKey && !event.shiftKey && lower === "k") {
      event.preventDefault();
      closePalette(true);
      return;
    }
    if (mod || event.altKey) {
      // Keep global/browser shortcuts quiet while the palette input owns focus.
      if (mod && ["c", "v", "x", "a", "z", "y"].indexOf(lower) === -1) event.preventDefault();
      return;
    }
    var count = state.paletteItems.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      movePaletteActive(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      movePaletteActive(-1);
    } else if (event.key === "Home" && count) {
      event.preventDefault();
      state.paletteActive = 0;
      syncPaletteActive(true);
    } else if (event.key === "End" && count) {
      event.preventDefault();
      state.paletteActive = count - 1;
      syncPaletteActive(true);
    } else if (event.key === "Enter") {
      event.preventDefault();
      runPaletteItem(state.paletteActive);
    } else if (event.key === "Escape") {
      event.preventDefault();
      closePalette(true);
    } else if (event.key === "Tab") {
      // Only the input is tabbable, so keep focus on it while the palette is open.
      event.preventDefault();
    }
  });

  paletteList.addEventListener("mousedown", function (event) {
    event.preventDefault();
  });

  paletteList.addEventListener("mousemove", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    var option = target ? target.closest("[data-palette-index]") : null;
    if (!option) return;
    var index = Number(option.getAttribute("data-palette-index"));
    if (index !== state.paletteActive) {
      state.paletteActive = index;
      syncPaletteActive(false);
    }
  });

  paletteList.addEventListener("click", function (event) {
    var target = event.target instanceof Element ? event.target : null;
    var option = target ? target.closest("[data-palette-index]") : null;
    if (!option) return;
    runPaletteItem(Number(option.getAttribute("data-palette-index")));
  });

  document.addEventListener("focusin", function (event) {
    if (!state.paletteOpen) return;
    if (event.target instanceof Node && palette.contains(event.target)) return;
    paletteInput.focus();
  });

  // -------------------------------------------------------------------------
  // Keyboard shortcuts (active while the chrome WebView has focus)
  // -------------------------------------------------------------------------

  document.addEventListener("keydown", function (event) {
    if (event.defaultPrevented) return;
    // The palette owns all keys while open; its input handles Escape/Arrows/Enter/Tab.
    if (state.paletteOpen) return;
    if (event.key === "Escape") {
      if (state.findOpen) {
        event.preventDefault();
        closeFindBar(true);
        return;
      }
      if (state.panel !== "none") {
        event.preventDefault();
        closePanel();
      }
      return;
    }
    if (isEditableTarget(event.target)) return;
    var mod = event.ctrlKey || event.metaKey;
    if (!mod || event.altKey) return;
    var key = event.key;
    var lower = key.length === 1 ? key.toLowerCase() : key;

    if (key === "Tab") {
      event.preventDefault();
      cycleActiveTab(event.shiftKey ? -1 : 1);
      return;
    }
    if (event.shiftKey) {
      if (lower === "b") {
        event.preventDefault();
        toggleLibrary("bookmarks");
      } else if (lower === "t") {
        event.preventDefault();
        send({ cmd: "reopen_tab" });
      } else if (lower === "z") {
        if (state.activeId === null) return;
        event.preventDefault();
        send({ cmd: "sleep_tab" });
      }
      return;
    }
    if (lower === "t") {
      event.preventDefault();
      requestNewTab();
    } else if (lower === "w") {
      if (state.activeId === null) return;
      event.preventDefault();
      closeTab(state.activeId);
    } else if (lower === "l") {
      event.preventDefault();
      focusOmnibox();
    } else if (lower === "j") {
      event.preventDefault();
      requestPanel("downloads");
    } else if (lower === "h") {
      event.preventDefault();
      toggleLibrary("history");
    } else if (lower === "d") {
      event.preventDefault();
      bookmarkActivePage();
    } else if (lower === "b") {
      event.preventDefault();
      bookmarkActivePage();
    } else if (lower === "k") {
      event.preventDefault();
      openPalette();
    } else if (lower === "f") {
      event.preventDefault();
      openFindBar();
    } else if (lower === ",") {
      event.preventDefault();
      requestPanel("settings");
    } else if (key >= "1" && key <= "9") {
      var tabs = currentTabs();
      if (!tabs.length) return;
      var index = key === "9" ? tabs.length - 1 : Number(key) - 1;
      if (index >= tabs.length) return;
      event.preventDefault();
      activateTabFromList(tabs[index].id);
    }
  });

  // -------------------------------------------------------------------------
  // Snapshot application
  // -------------------------------------------------------------------------

  function update(snapshot) {
    if (!snapshot || typeof snapshot !== "object" || !Array.isArray(snapshot.tabs)) return;
    state.snapshot = snapshot;
    state.httpsOnly = snapshot.https_only !== false;
    var speedLimit = Number(snapshot.speed_limit_kbps);
    state.speedLimitKbps = isFinite(speedLimit) && speedLimit > 0
      ? Math.min(1048576, Math.floor(speedLimit))
      : 0;
    state.verticalTabs = snapshot.vertical_tabs === true;
    state.splitView = snapshot.split_view === true;
    state.accent = typeof snapshot.accent === "string" && /^#[0-9a-fA-F]{6}$/.test(snapshot.accent)
      ? snapshot.accent
      : null;
    state.density = DENSITIES.indexOf(snapshot.density) === -1 ? "comfortable" : snapshot.density;
    var scale = Math.round(Number(snapshot.ui_scale));
    state.uiScale = isFinite(scale) ? Math.max(90, Math.min(150, scale)) : 100;
    state.tabStyle = TAB_STYLES.indexOf(snapshot.tab_style) === -1 ? "rounded" : snapshot.tab_style;
    state.monochromeIcons = snapshot.monochrome_icons === true;
    state.reduceMotion = snapshot.reduce_motion === true;
    state.downloads = normalizeDownloads(snapshot.downloads);
    state.bookmarks = normalizeLinks(snapshot.bookmarks);
    state.history = normalizeLinks(snapshot.history);
    state.closed = normalizeLinks(snapshot.closed);
    state.mods = normalizeMods(snapshot.mods);
    mergeStrings(snapshot.strings);
    applyStrings();
    applyTheme(snapshot.theme, state.accent);
    applyAppearance();
    applyLayoutClasses();

    var tabs = snapshot.tabs.filter(function (tab) {
      return tab && typeof tab === "object" && typeof tab.id === "number" && isFinite(tab.id);
    });
    var activeId = null;
    if (snapshot.active_id !== null && snapshot.active_id !== undefined) {
      activeId = snapshot.active_id;
    } else {
      var marked = tabs.find(function (tab) { return tab.active === true; });
      if (marked) activeId = marked.id;
    }

    var previousActive = state.activeId;
    reconcileTabs(tabs, activeId);
    var activeTab = reconcileChrome(tabs, activeId);

    if (activeTab && activeTab.id !== previousActive) {
      var activeEntry = tabElements.get(activeTab.id);
      if (activeEntry && typeof activeEntry.root.scrollIntoView === "function") {
        activeEntry.root.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
    }

    var nextPanel = PANELS.indexOf(snapshot.panel) === -1 ? "none" : snapshot.panel;
    if (state.activeId !== previousActive || nextPanel !== state.panel) {
      hideOmniboxSuggestions();
      if (state.paletteOpen) closePalette(false);
      if (state.findOpen) closeFindBar(false);
    }

    reconcilePanel();
    renderShieldsBadge();

    if (state.focusOmniboxOnUpdate) {
      focusOmnibox();
    } else if (state.focusActiveOnUpdate) {
      focusActiveTab();
    }
    state.focusOmniboxOnUpdate = false;
    state.focusActiveOnUpdate = false;
  }

  window.__fulgens = Object.freeze({ update: update });
  send({ cmd: "ready" });
})();
