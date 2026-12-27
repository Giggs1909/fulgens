(function () {
  "use strict";

  var START_URL = "fulgens://localhost/start.html";
  var THEMES = ["dark", "light", "amoled"];

  var tabsEl = document.getElementById("tabs");
  var template = document.getElementById("tab-template");
  var newTabButton = document.getElementById("new-tab");
  var backButton = document.getElementById("back");
  var forwardButton = document.getElementById("forward");
  var reloadButton = document.getElementById("reload");
  var themeButton = document.getElementById("theme-toggle");
  var themeLink = document.getElementById("theme-css");
  var omniboxForm = document.getElementById("omnibox-form");
  var omnibox = document.getElementById("omnibox");

  var tabElements = new Map();
  var mouseDownInOmnibox = false;

  var state = {
    snapshot: { tabs: [], active_id: null, theme: null, strings: {} },
    strings: {},
    activeId: null,
    activeUrl: "",
    appliedTheme: null,
    omniboxDirty: false,
    focusOmniboxOnUpdate: false,
    focusActiveOnUpdate: false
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

  // -------------------------------------------------------------------------
  // Strings and theme
  // -------------------------------------------------------------------------

  function mergeStrings(next) {
    if (!next || typeof next !== "object") return;
    var merged = {};
    var key;
    for (key in state.strings) {
      if (Object.prototype.hasOwnProperty.call(state.strings, key)) {
        merged[key] = state.strings[key];
      }
    }
    for (key in next) {
      if (Object.prototype.hasOwnProperty.call(next, key) && typeof next[key] === "string") {
        merged[key] = next[key];
      }
    }
    state.strings = merged;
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
    tabElements.forEach(function (entry) {
      setLabel(entry.close, strings.tab_close);
    });
  }

  function applyTheme(theme) {
    if (THEMES.indexOf(theme) === -1 || state.appliedTheme === theme) return;
    state.appliedTheme = theme;
    document.documentElement.dataset.theme = theme;
    if (themeLink) themeLink.href = "theme.css?theme=" + encodeURIComponent(theme);
    try {
      // Built-in pages (the start page) listen for this to reload theme.css live.
      window.localStorage.setItem("fulgens-theme", theme);
    } catch (error) {
      // Storage may be unavailable; built-in pages then pick the theme up on reload.
    }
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
    backButton.disabled = !(activeTab && activeTab.can_back === true);
    forwardButton.disabled = !(activeTab && activeTab.can_forward === true);
    reloadButton.disabled = !activeTab;
    syncOmnibox();
    return activeTab;
  }

  omniboxForm.addEventListener("submit", function (event) {
    event.preventDefault();
    var input = omnibox.value.trim();
    state.omniboxDirty = false;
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
    if (!state.omniboxDirty) return;
    state.omniboxDirty = false;
    syncOmnibox();
  });

  omnibox.addEventListener("keydown", function (event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    state.omniboxDirty = false;
    syncOmnibox();
    omnibox.blur();
  });

  newTabButton.addEventListener("click", requestNewTab);
  backButton.addEventListener("click", function () { send({ cmd: "back" }); });
  forwardButton.addEventListener("click", function () { send({ cmd: "forward" }); });
  reloadButton.addEventListener("click", function () { send({ cmd: "reload" }); });
  themeButton.addEventListener("click", function () { send({ cmd: "cycle_theme" }); });
  tabsEl.addEventListener("keydown", handleTabListKeydown);

  // -------------------------------------------------------------------------
  // Keyboard shortcuts (active while the chrome WebView has focus)
  // -------------------------------------------------------------------------

  document.addEventListener("keydown", function (event) {
    if (event.defaultPrevented) return;
    var mod = event.ctrlKey || event.metaKey;
    if (!mod || event.altKey) return;
    var key = event.key;
    var lower = key.length === 1 ? key.toLowerCase() : key;

    if (key === "Tab") {
      event.preventDefault();
      cycleActiveTab(event.shiftKey ? -1 : 1);
      return;
    }
    if (event.shiftKey) return;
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
    } else if (key >= "1" && key <= "9") {
      var tabs = state.snapshot.tabs;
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
    mergeStrings(snapshot.strings);
    applyStrings();
    applyTheme(snapshot.theme);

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
