(function () {
  if (window.__fulgensZapperActive) return;
  window.__fulgensZapperActive = true;

  var box = document.createElement("div");
  box.id = "__fulgens_zapper_box";
  box.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;border:2px solid #ff3b30;background:rgba(255,59,48,.18);border-radius:3px;transition:all 40ms linear;";
  var label = document.createElement("div");
  label.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;background:#111;color:#fff;font:12px/1.4 system-ui,sans-serif;padding:3px 7px;border-radius:4px;max-width:360px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;";
  var current = null;

  function selectorFor(el) {
    if (!el || el.nodeType !== 1) return "";
    if (el.id && document.querySelectorAll("#" + CSS.escape(el.id)).length === 1) return "#" + CSS.escape(el.id);
    var parts = [];
    while (el && el.nodeType === 1 && el !== document.documentElement && parts.length < 6) {
      var tag = el.tagName.toLowerCase();
      var part = tag;
      if (el.id) {
        part = "#" + CSS.escape(el.id);
        parts.unshift(part);
        break;
      }
      var classes = Array.prototype.slice.call(el.classList || []).filter(function (name) {
        return /^[A-Za-z_][A-Za-z0-9_-]*$/.test(name);
      }).slice(0, 2);
      if (classes.length) part += "." + classes.map(function (name) { return CSS.escape(name); }).join(".");
      var parent = el.parentElement;
      if (parent) {
        var same = Array.prototype.filter.call(parent.children, function (child) { return child.tagName === el.tagName; });
        if (same.length > 1) part += ":nth-of-type(" + (same.indexOf(el) + 1) + ")";
      }
      parts.unshift(part);
      el = parent;
    }
    return parts.join(" > ");
  }

  function draw(el) {
    current = el;
    if (!el) {
      box.style.display = "none";
      label.style.display = "none";
      return;
    }
    var r = el.getBoundingClientRect();
    box.style.display = "block";
    box.style.left = r.left + "px";
    box.style.top = r.top + "px";
    box.style.width = Math.max(0, r.width) + "px";
    box.style.height = Math.max(0, r.height) + "px";
    label.textContent = selectorFor(el);
    label.style.display = "block";
    label.style.left = Math.max(4, Math.min(r.left, window.innerWidth - 370)) + "px";
    label.style.top = (r.top > 28 ? r.top - 25 : r.bottom + 4) + "px";
  }

  function onMove(event) {
    draw(event.target instanceof Element ? event.target : null);
  }

  function cleanup() {
    window.__fulgensZapperActive = false;
    window.removeEventListener("mousemove", onMove, true);
    window.removeEventListener("click", onClick, true);
    window.removeEventListener("keydown", onKey, true);
    if (box.parentNode) box.parentNode.removeChild(box);
    if (label.parentNode) label.parentNode.removeChild(label);
  }

  function onClick(event) {
    event.preventDefault();
    event.stopPropagation();
    event.stopImmediatePropagation();
    var el = current || (event.target instanceof Element ? event.target : null);
    var selector = selectorFor(el);
    cleanup();
    if (selector && window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage("fulgens-zap:" + selector);
    }
  }

  function onKey(event) {
    if (event.key === "Escape") {
      event.preventDefault();
      cleanup();
    }
  }

  box.style.display = "none";
  label.style.display = "none";
  (document.documentElement || document.body).appendChild(box);
  (document.documentElement || document.body).appendChild(label);
  window.addEventListener("mousemove", onMove, true);
  window.addEventListener("click", onClick, true);
  window.addEventListener("keydown", onKey, true);
})();
