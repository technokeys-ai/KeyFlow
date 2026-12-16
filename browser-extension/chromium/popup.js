const api = typeof browser !== "undefined" ? browser : chrome;

const badge = document.getElementById("status-badge");
const chkEnabled = document.getElementById("chk-enabled");
const chkFloating = document.getElementById("chk-floating");
const btnExclude = document.getElementById("btn-exclude");
const btnCapture = document.getElementById("btn-capture-page");

let currentHost = "";
let currentUrl = "";

api.runtime.sendMessage({ type: "KEYFLOW_PING" }, (resp) => {
  if (resp?.online) {
    badge.textContent = "Connected";
    badge.className = "badge online";
  } else {
    badge.textContent = "KeyFlow Offline";
    badge.className = "badge offline";
  }
});

api.tabs.query({ active: true, currentWindow: true }, (tabs) => {
  const tab = tabs?.[0];
  if (tab?.url) {
    currentUrl = tab.url;
    try {
      currentHost = new URL(tab.url).hostname.toLowerCase();
    } catch {}
  }

  api.storage.local.get(
    { enabled: true, floatingButton: true, excludedHosts: [] },
    (cfg) => {
      chkEnabled.checked = cfg.enabled;
      chkFloating.checked = cfg.floatingButton;
      updateExcludeBtn(cfg.excludedHosts);
    }
  );
});

function updateExcludeBtn(list) {
  if (!currentHost) {
    btnExclude.style.display = "none";
    return;
  }
  const isEx = list.includes(currentHost);
  btnExclude.textContent = isEx
    ? `Re-enable on ${currentHost}`
    : `Exclude ${currentHost}`;
}

chkEnabled.addEventListener("change", () => {
  api.storage.local.set({ enabled: chkEnabled.checked });
});

chkFloating.addEventListener("change", () => {
  api.storage.local.set({ floatingButton: chkFloating.checked });
});

btnExclude.addEventListener("click", () => {
  if (!currentHost) return;
  api.storage.local.get({ excludedHosts: [] }, (cfg) => {
    const set = new Set(cfg.excludedHosts);
    if (set.has(currentHost)) set.delete(currentHost);
    else set.add(currentHost);
    const next = Array.from(set);
    api.storage.local.set({ excludedHosts: next }, () => updateExcludeBtn(next));
  });
});

btnCapture.addEventListener("click", () => {
  if (!currentUrl) return;
  api.runtime.sendMessage({ type: "KEYFLOW_CAPTURE_VIDEO", url: currentUrl }, () => {
    btnCapture.textContent = "✓ Sent to KeyFlow!";
    setTimeout(() => window.close(), 700);
  });
});
