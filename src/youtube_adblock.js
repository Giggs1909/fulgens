(function () {
  var host = location.hostname.toLowerCase();
  if (!(host === "youtube.com" || host.slice(-12) === ".youtube.com" || host === "youtu.be")) return;
  if (window.__fulgensYouTubeAdblock) return;
  window.__fulgensYouTubeAdblock = true;

  function strip(obj) {
    if (!obj || typeof obj !== "object") return obj;
    ["adPlacements", "playerAds", "adSlots", "adBreakHeartbeatParams", "adParams", "adBreakParams"].forEach(function (key) {
      if (key in obj) {
        try { delete obj[key]; } catch (e) { obj[key] = undefined; }
      }
    });
    if (obj.playerResponse) strip(obj.playerResponse);
    if (obj.contents) strip(obj.contents);
    if (obj.response) strip(obj.response);
    if (obj.player) {
      if (obj.player.adPlacements) obj.player.adPlacements = [];
      if (obj.player.playerAds) obj.player.playerAds = [];
      if (obj.player.adSlots) obj.player.adSlots = [];
    }
    return obj;
  }

  function cleanData(value) {
    try { return strip(value); } catch (e) { return value; }
  }

  ["ytInitialPlayerResponse", "ytInitialData"].forEach(function (name) {
    var stored = window[name];
    try {
      Object.defineProperty(window, name, {
        configurable: true,
        enumerable: true,
        get: function () { return stored; },
        set: function (value) { stored = cleanData(value); }
      });
    } catch (e) {}
  });

  var css = document.createElement("style");
  css.id = "__fulgens_youtube_adblock";
  css.textContent = [
    "#masthead-ad, #player-ads, #panels ytd-ad-slot-renderer, ytd-ad-slot-renderer,",
    "ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer,",
    "ytd-promoted-video-renderer, ytd-companion-slot-renderer,",
    "ytd-display-ad-renderer, ytd-banner-promo-renderer-background,",
    "tp-yt-paper-dialog:has(ytd-enforcement-message-view-model),",
    ".ytp-ad-overlay-slot, .ytp-ad-image-overlay, .ytp-ad-text-overlay,",
    ".ytp-ad-player-overlay, .ytp-ad-survey, .video-ads { display: none !important; }",
    ".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button { display: block !important; visibility: visible !important; }"
  ].join("\n");
  function mountCss() {
    if (!document.getElementById("__fulgens_youtube_adblock")) {
      (document.head || document.documentElement).appendChild(css);
    }
  }
  if (document.documentElement) mountCss(); else document.addEventListener("DOMContentLoaded", mountCss, { once: true });

  function fixPlayerResponse(data) {
    return cleanData(data);
  }

  var originalFetch = window.fetch;
  if (typeof originalFetch === "function") {
    window.fetch = function (input, init) {
      var url = typeof input === "string" ? input : (input && input.url) || "";
      var pending = originalFetch.apply(this, arguments);
      if (url.indexOf("/youtubei/v1/player") === -1 && url.indexOf("/youtubei/v1/next") === -1) return pending;
      return pending.then(function (response) {
        try {
          return response.clone().json().then(function (body) {
            fixPlayerResponse(body);
            var headers = new Headers(response.headers);
            headers.delete("content-length");
            headers.set("content-type", "application/json");
            return new Response(JSON.stringify(body), { status: response.status, statusText: response.statusText, headers: headers });
          }).catch(function () { return response; });
        } catch (e) { return response; }
      });
    };
  }

  var open = XMLHttpRequest.prototype.open;
  var send = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (method, url) {
    this.__fulgensYouTubeAdUrl = typeof url === "string" ? url : "";
    return open.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function () {
    var url = this.__fulgensYouTubeAdUrl || "";
    if (url.indexOf("/youtubei/v1/player") !== -1 || url.indexOf("/youtubei/v1/next") !== -1) {
      this.addEventListener("readystatechange", function () {
        if (this.readyState === 4 && this.responseType === "json" && this.response) fixPlayerResponse(this.response);
        if (this.readyState === 4 && (this.responseType === "" || this.responseType === "text")) {
          try {
            var parsed = JSON.parse(this.responseText);
            fixPlayerResponse(parsed);
            Object.defineProperty(this, "responseText", { configurable: true, value: JSON.stringify(parsed) });
            Object.defineProperty(this, "response", { configurable: true, value: this.responseType === "json" ? parsed : JSON.stringify(parsed) });
          } catch (e) {}
        }
      });
    }
    return send.apply(this, arguments);
  };

  function nudgeAds() {
    document.querySelectorAll(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button, .videoAdUiSkipButton").forEach(function (button) {
      try { button.click(); } catch (e) {}
    });
    var player = document.querySelector("#movie_player");
    if (!player || !player.classList) return;
    var showingAd = player.classList.contains("ad-showing") || player.classList.contains("ad-interrupting");
    var video = player.querySelector("video.html5-main-video, video");
    if (showingAd && video) {
      try {
        if (!video.muted) video.muted = true;
        if (isFinite(video.duration) && video.duration > 0 && video.currentTime < video.duration - 0.1) {
          video.currentTime = video.duration;
        }
      } catch (e) {}
    }
  }
  setInterval(nudgeAds, 700);
  document.addEventListener("DOMContentLoaded", function () { mountCss(); nudgeAds(); }, { once: true });
})();
