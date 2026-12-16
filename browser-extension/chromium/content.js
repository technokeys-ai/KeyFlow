(() => {
  if (window.__KEYFLOW_EXT_LOADED__) return;
  window.__KEYFLOW_EXT_LOADED__ = true;

  const api = typeof browser !== "undefined" ? browser : chrome;
  let detectedStreams = [];
  let floatingPill = null;
  let hoverBtn = null;
  let hoveredTargetUrl = "";
  let hoveredIsMedia = false;
  let dismissedForUrl = "";
  let lastUrl = location.href;
  let cfgCache = { floatingButton: true, excludedHosts: [] };

  function refreshConfig() {
    try {
      api.storage?.local?.get({ floatingButton: true, excludedHosts: [] }, (res) => {
        if (res) cfgCache = { floatingButton: res.floatingButton !== false, excludedHosts: res.excludedHosts || [] };
        syncFloatingPill();
      });
    } catch {
      syncFloatingPill();
    }
  }

  api.storage?.onChanged?.addListener(() => refreshConfig());

  function isExcluded() {
    const host = location.hostname.toLowerCase();
    return cfgCache.excludedHosts.some((h) => host === h || host.endsWith("." + h));
  }

  // 1. Alt-Click temporary bypass for native browser download
  window.addEventListener(
    "mousedown",
    (e) => {
      if (e.altKey && e.button === 0) {
        try {
          api.runtime.sendMessage({ type: "KEYFLOW_ALT_BYPASS" });
        } catch {}
      }
    },
    true
  );

  // 2. Collect all downloadable links + receive detected HLS/DASH streams
  api.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg?.type === "KEYFLOW_COLLECT_LINKS") {
      const exts = /\.(zip|rar|7z|exe|msi|iso|mp4|mkv|webm|mp3|flac|pdf|apk|dmg|tar\.gz|tgz|jpg|jpeg|png|webp)(\?|$)/i;
      const urls = new Set();
      document.querySelectorAll("a[href]").forEach((a) => {
        const href = a.href;
        if (href && (href.startsWith("http://") || href.startsWith("https://")) && exts.test(href)) {
          urls.add(href);
        }
      });
      document.querySelectorAll("img[src]").forEach((img) => {
        if (img.naturalWidth >= 300 && img.src.startsWith("http")) {
          urls.add(img.src);
        }
      });
      sendResponse({ urls: Array.from(urls) });
      return false;
    }

    if (msg?.type === "KEYFLOW_STREAM_DETECTED" && msg.streamUrl) {
      if (!detectedStreams.includes(msg.streamUrl)) {
        detectedStreams.push(msg.streamUrl);
        syncFloatingPill();
      }
    }
    return false;
  });

  function isVideoPlatformPage() {
    const h = location.hostname.toLowerCase();
    const p = location.pathname.toLowerCase();
    if (h.includes("youtube.com")) return p.startsWith("/watch") || p.startsWith("/shorts");
    if (h.includes("youtu.be")) return true;
    if (h.includes("tiktok.com")) return true;
    if (h.includes("instagram.com")) return p.includes("/reel") || p.includes("/p/") || p.includes("/tv/");
    if (h.includes("x.com") || h.includes("twitter.com")) return p.includes("/status/");
    if (h.includes("facebook.com") || h.includes("fb.watch")) return p.includes("/watch") || p.includes("/reel") || p.includes("/video");
    if (h.includes("twitch.tv") || h.includes("vimeo.com") || h.includes("dailymotion.com") || h.includes("soundcloud.com") || h.includes("reddit.com")) {
      return true;
    }
    return false;
  }

  function hasPlayableVideo() {
    if (isVideoPlatformPage() || detectedStreams.length > 0) return true;
    const vids = document.querySelectorAll("video");
    for (const v of vids) {
      const r = v.getBoundingClientRect();
      if (r.width >= 200 && r.height >= 120) return true;
    }
    return false;
  }

  function setButtonLabel(el, text, color, showArrow = false) {
    if (!el) return;
    const nodes = [];
    if (showArrow) {
      const arrow = document.createElement("span");
      arrow.textContent = "↓";
      arrow.style.color = "#00E5FF";
      arrow.style.fontWeight = "900";
      arrow.style.marginRight = "5px";
      nodes.push(arrow);
    }
    const span = document.createElement("span");
    span.textContent = text;
    if (color) {
      span.style.color = color;
      span.style.fontWeight = "700";
    }
    nodes.push(span);
    el.replaceChildren(...nodes);
  }

  function sendUrlToKeyFlow(url, openInspector, feedbackEl, defaultLabel) {
    setButtonLabel(feedbackEl, "Sending...", "#00E5FF", false);
    try {
      api.runtime.sendMessage(
        {
          type: "KEYFLOW_CAPTURE_VIDEO",
          url,
          openInspector,
        },
        (resp) => {
          const err = api.runtime?.lastError;
          if (feedbackEl) {
            if (!err && resp?.ok) {
              setButtonLabel(feedbackEl, "✓ Sent to KeyFlow", "#10B981", false);
            } else {
              setButtonLabel(feedbackEl, "Open KeyFlow App", "#F43F5E", false);
            }
            setTimeout(() => {
              setButtonLabel(feedbackEl, defaultLabel, null, true);
            }, 2000);
          }
        }
      );
    } catch {
      if (feedbackEl) {
        setButtonLabel(feedbackEl, "Reload Page (F5)", "#F59E0B", false);
        setTimeout(() => {
          setButtonLabel(feedbackEl, defaultLabel, null, true);
        }, 2000);
      }
    }
  }

  function findPrimaryVideoElement() {
    const ytPlayer = document.querySelector("#movie_player");
    if (ytPlayer) {
      const r = ytPlayer.getBoundingClientRect();
      if (r.width >= 240 && r.height >= 140) return ytPlayer;
    }
    let best = null;
    let bestArea = 0;
    document.querySelectorAll("video").forEach((v) => {
      const r = v.getBoundingClientRect();
      const area = r.width * r.height;
      if (r.width >= 200 && r.height >= 120 && area > bestArea) {
        bestArea = area;
        best = v;
      }
    });
    return best;
  }

  function positionFloatingPill() {
    if (!floatingPill) return;
    if (document.fullscreenElement) {
      floatingPill.style.display = "none";
      if (hoverBtn) hoverBtn.style.display = "none";
      return;
    }
    const videoEl = findPrimaryVideoElement();
    if (!videoEl) {
      floatingPill.style.display = "none";
      return;
    }
    const rect = videoEl.getBoundingClientRect();
    if (rect.bottom < 0 || rect.top > window.innerHeight || rect.width < 200) {
      floatingPill.style.display = "none";
      return;
    }
    floatingPill.style.display = "flex";
    const pillW = floatingPill.offsetWidth || 185;
    const topPos = rect.top >= 40 ? rect.top - 36 : Math.max(8, rect.top + 10);
    const leftPos = Math.min(window.innerWidth - pillW - 10, Math.max(8, rect.right - pillW));
    floatingPill.style.top = `${topPos}px`;
    floatingPill.style.left = `${leftPos}px`;
    floatingPill.style.right = "auto";
    floatingPill.style.bottom = "auto";
  }

  // 3. Video-Anchored Floating Capture Bar (Positioned right above the video player like IDM!)
  function syncFloatingPill() {
    if (!cfgCache.floatingButton || isExcluded() || dismissedForUrl === location.href || !hasPlayableVideo()) {
      if (floatingPill) {
        floatingPill.remove();
        floatingPill = null;
      }
      return;
    }
    if (floatingPill && document.body.contains(floatingPill)) {
      positionFloatingPill();
      return;
    }

    const wrap = document.createElement("div");
    wrap.id = "keyflow-floating-capture";
    Object.assign(wrap.style, {
      position: "fixed",
      top: "12px",
      left: "12px",
      zIndex: "2147483647",
      display: "flex",
      alignItems: "center",
      gap: "6px",
      padding: "5px 8px 5px 11px",
      borderRadius: "10px",
      background: "rgba(11, 14, 20, 0.92)",
      color: "#EEF2F8",
      border: "1px solid rgba(0, 229, 255, 0.55)",
      boxShadow: "0 8px 22px rgba(0, 0, 0, 0.48)",
      fontFamily: "Segoe UI, system-ui, sans-serif",
      fontSize: "12px",
      fontWeight: "600",
      backdropFilter: "blur(12px)",
    });

    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    const defaultLabel = "Download with KeyFlow";
    setButtonLabel(mainBtn, defaultLabel, null, true);
    Object.assign(mainBtn.style, {
      all: "unset",
      display: "flex",
      alignItems: "center",
      cursor: "pointer",
      color: "#EEF2F8",
    });
    mainBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const rawSrc = document.querySelector("video")?.currentSrc || "";
      const safeSrc = rawSrc && !rawSrc.startsWith("blob:") && !rawSrc.startsWith("data:") ? rawSrc : "";
      const targetUrl = isVideoPlatformPage()
        ? location.href
        : detectedStreams[0] || safeSrc || location.href;
      sendUrlToKeyFlow(targetUrl, true, mainBtn, defaultLabel);
    });

    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.textContent = "×";
    closeBtn.title = "Hide on this page";
    Object.assign(closeBtn.style, {
      all: "unset",
      width: "18px",
      height: "18px",
      display: "flex",
      alignItems: "center",
      justifyContent: "center",
      borderRadius: "9999px",
      cursor: "pointer",
      color: "#94A3B8",
      fontSize: "14px",
      marginLeft: "4px",
    });
    closeBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      dismissedForUrl = location.href;
      wrap.remove();
      floatingPill = null;
    });

    wrap.appendChild(mainBtn);
    wrap.appendChild(closeBtn);
    (document.body || document.documentElement).appendChild(wrap);
    floatingPill = wrap;
    positionFloatingPill();
    requestAnimationFrame(positionFloatingPill);
  }

  window.addEventListener("scroll", positionFloatingPill, { passive: true });
  window.addEventListener("resize", positionFloatingPill, { passive: true });
  document.addEventListener("fullscreenchange", positionFloatingPill);

  // 4. Smart Hover Capture Popup on Large Images (>= 180x180) & Embedded Videos
  function ensureHoverButton() {
    if (hoverBtn && document.body.contains(hoverBtn)) return hoverBtn;
    const btn = document.createElement("button");
    btn.id = "keyflow-hover-capture";
    btn.type = "button";
    const defaultLabel = "KeyFlow";
    setButtonLabel(btn, defaultLabel, null, true);
    Object.assign(btn.style, {
      position: "fixed",
      zIndex: "2147483647",
      display: "none",
      alignItems: "center",
      padding: "5px 10px",
      borderRadius: "8px",
      background: "rgba(11, 14, 20, 0.92)",
      color: "#EEF2F8",
      border: "1px solid rgba(0, 229, 255, 0.5)",
      boxShadow: "0 6px 18px rgba(0, 0, 0, 0.45)",
      fontFamily: "Segoe UI, system-ui, sans-serif",
      fontSize: "11px",
      fontWeight: "600",
      cursor: "pointer",
    });
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (hoveredTargetUrl) {
        sendUrlToKeyFlow(hoveredTargetUrl, hoveredIsMedia, btn, defaultLabel);
      }
    });
    (document.body || document.documentElement).appendChild(btn);
    hoverBtn = btn;
    return btn;
  }

  let hideHoverTimer = null;

  document.addEventListener(
    "mouseover",
    (e) => {
      if (!cfgCache.floatingButton || isExcluded() || document.fullscreenElement) {
        if (hoverBtn) hoverBtn.style.display = "none";
        return;
      }
      const target = e.target;
      if (!target || target === hoverBtn || hoverBtn?.contains(target)) {
        if (hideHoverTimer) clearTimeout(hideHoverTimer);
        return;
      }

      // Hover capture button is for large Images ONLY (videos already have the dedicated top capture bar!)
      if (target.tagName === "IMG") {
        const rect = target.getBoundingClientRect();
        const src = target.currentSrc || target.src || "";
        if (rect.width >= 180 && rect.height >= 180 && src.startsWith("http")) {
          if (hideHoverTimer) clearTimeout(hideHoverTimer);
          hoveredTargetUrl = src;
          hoveredIsMedia = false;
          const btn = ensureHoverButton();
          btn.style.top = `${Math.max(8, rect.top + 10)}px`;
          btn.style.left = `${Math.max(8, rect.right - 92)}px`;
          btn.style.display = "flex";
          return;
        }
      }

      if (hoverBtn && hoverBtn.style.display !== "none") {
        if (hideHoverTimer) clearTimeout(hideHoverTimer);
        hideHoverTimer = setTimeout(() => {
          if (hoverBtn) hoverBtn.style.display = "none";
        }, 350);
      }
    },
    true
  );

  // Watch SPA URL changes (YouTube, TikTok, Instagram, X)
  setInterval(() => {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      dismissedForUrl = "";
      detectedStreams = [];
      if (floatingPill) {
        floatingPill.remove();
        floatingPill = null;
      }
    }
    syncFloatingPill();
  }, 1500);

  refreshConfig();
})();
