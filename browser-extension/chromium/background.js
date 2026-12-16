const BRIDGE_URL = "http://127.0.0.1:47821";
const api = typeof browser !== "undefined" ? browser : chrome;

let altBypassUntil = 0;
const tabStreams = new Map(); // tabId -> Set<streamUrl>

const DEFAULT_CFG = {
  enabled: true,
  floatingButton: true,
  excludedHosts: [],
  token: "",
};

async function getConfig() {
  return new Promise((resolve) => {
    api.storage.local.get(DEFAULT_CFG, (res) => resolve({ ...DEFAULT_CFG, ...res }));
  });
}

async function isKeyFlowOnline() {
  try {
    const res = await fetch(`${BRIDGE_URL}/v1/ping`, { method: "GET" });
    if (!res.ok) return null;
    return await res.json();
  } catch {
    return null;
  }
}

async function getCookieHeaderForUrl(url) {
  try {
    if (!api.cookies || !api.cookies.getAll) return "";
    const cookies = await new Promise((resolve) => {
      api.cookies.getAll({ url }, (list) => resolve(list || []));
    });
    return cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  } catch {
    return "";
  }
}

async function sendToKeyFlow(payload) {
  const cfg = await getConfig();
  const cookies = payload.cookies ?? (await getCookieHeaderForUrl(payload.url));
  const headers = {
    "Content-Type": "application/json",
  };
  if (cfg.token) {
    headers["X-KeyFlow-Token"] = cfg.token;
  }
  const res = await fetch(`${BRIDGE_URL}/v1/download`, {
    method: "POST",
    headers,
    body: JSON.stringify({
      ...payload,
      cookies,
      userAgent: navigator.userAgent,
    }),
  });
  return res.ok;
}

async function sendBatchToKeyFlow(urls, referrer) {
  const cfg = await getConfig();
  const headers = { "Content-Type": "application/json" };
  if (cfg.token) headers["X-KeyFlow-Token"] = cfg.token;
  const res = await fetch(`${BRIDGE_URL}/v1/batch`, {
    method: "POST",
    headers,
    body: JSON.stringify({ urls, referrer }),
  });
  return res.ok;
}

// 1. Setup Context Menus
function setupContextMenus() {
  if (!api.contextMenus) return;
  api.contextMenus.removeAll(() => {
    api.contextMenus.create({
      id: "keyflow-download-link",
      title: "Download with KeyFlow",
      contexts: ["link", "video", "audio", "image"],
    });
    api.contextMenus.create({
      id: "keyflow-download-all",
      title: "Download all links with KeyFlow",
      contexts: ["page"],
    });
  });
}

api.runtime.onInstalled.addListener(setupContextMenus);
api.runtime.onStartup?.addListener(setupContextMenus);

api.contextMenus?.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "keyflow-download-link") {
    let targetUrl = info.linkUrl || info.srcUrl || "";
    const pageUrl = info.pageUrl || tab?.url || "";
    // Never send browser-internal blob:/data: video URLs (e.g. YouTube/TikTok MSE players)!
    if (!targetUrl || targetUrl.startsWith("blob:") || targetUrl.startsWith("data:")) {
      const streams = tab?.id != null ? Array.from(tabStreams.get(tab.id) || []) : [];
      targetUrl = pageUrl || streams[0] || "";
    }
    if (targetUrl) {
      await sendToKeyFlow({
        url: targetUrl,
        referrer: pageUrl,
        openInspector: targetUrl === pageUrl,
      });
    }
  } else if (info.menuItemId === "keyflow-download-all" && tab?.id != null) {
    api.tabs.sendMessage(tab.id, { type: "KEYFLOW_COLLECT_LINKS" }, async (resp) => {
      if (resp?.urls?.length) {
        await sendBatchToKeyFlow(resp.urls, tab.url || "");
      }
    });
  }
});

// 2. Intercept Browser Downloads (with Alt-click bypass & excluded sites!)
api.downloads?.onCreated.addListener(async (item) => {
  try {
    if (!item.url || (!item.url.startsWith("http://") && !item.url.startsWith("https://"))) {
      return;
    }
    // Alt-click temporary bypass (3s window)
    if (Date.now() < altBypassUntil) {
      return;
    }

    const cfg = await getConfig();
    if (!cfg.enabled) return;

    const host = new URL(item.url).hostname.toLowerCase();
    if (cfg.excludedHosts.some((h) => host === h || host.endsWith("." + h))) {
      return;
    }

    const ping = await isKeyFlowOnline();
    if (!ping?.ok) return; // KeyFlow not running -> let browser handle seamlessly

    // Cancel browser download & forward to KeyFlow with full cookies + referrer
    api.downloads.cancel(item.id, () => {
      api.downloads.erase({ id: item.id });
    });

    await sendToKeyFlow({
      url: item.finalUrl || item.url,
      filename: item.filename ? item.filename.split(/[\\/]/).pop() : undefined,
      referrer: item.referrer || "",
    });
  } catch {
    // Fallback to browser download on any error
  }
});

// 3. Sniff HLS (.m3u8) & DASH (.mpd) Streams per Tab
api.webRequest?.onBeforeRequest.addListener(
  (details) => {
    if (details.tabId < 0) return;
    const u = details.url || "";
    if (/\.(m3u8|mpd)(\?|$)/i.test(u)) {
      if (!tabStreams.has(details.tabId)) {
        tabStreams.set(details.tabId, new Set());
      }
      const set = tabStreams.get(details.tabId);
      if (set.size < 12 && !set.has(u)) {
        set.add(u);
        api.tabs.sendMessage(details.tabId, {
          type: "KEYFLOW_STREAM_DETECTED",
          streamUrl: u,
        }).catch?.(() => {});
      }
    }
  },
  { urls: ["<all_urls>"] }
);

api.tabs?.onRemoved.addListener((tabId) => {
  tabStreams.delete(tabId);
});

// 4. Messages from Content Script & Popup
api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg?.type === "KEYFLOW_ALT_BYPASS") {
    altBypassUntil = Date.now() + 3500;
    sendResponse({ ok: true });
    return false;
  }

  if (msg?.type === "KEYFLOW_PING") {
    isKeyFlowOnline().then((data) => sendResponse({ online: Boolean(data?.ok), data }));
    return true;
  }

  if (msg?.type === "KEYFLOW_CAPTURE_VIDEO") {
    sendToKeyFlow({
      url: msg.url,
      referrer: sender?.tab?.url || "",
      openInspector: msg.openInspector !== false,
    })
      .then((ok) => sendResponse({ ok }))
      .catch(() => sendResponse({ ok: false }));
    return true;
  }

  if (msg?.type === "KEYFLOW_GET_STREAMS" && sender?.tab?.id != null) {
    const list = Array.from(tabStreams.get(sender.tab.id) || []);
    sendResponse({ streams: list });
    return false;
  }
  return false;
});
