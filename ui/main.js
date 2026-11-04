const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

async function refreshKeyState() {
  const has = await invoke("has_api_key");
  $("keyState").textContent = has
    ? "Saved in Windows Credential Manager. Leave blank to keep it."
    : "No key saved yet.";
}

async function load() {
  const s = await invoke("get_settings");
  $("hotkey").value = s.hotkey;
  $("model").value = s.model;
  $("enabled").checked = s.enabled;
  await refreshKeyState();
}

$("settings").addEventListener("submit", async (e) => {
  e.preventDefault();
  const msg = $("saveMsg");
  msg.className = "msg";
  try {
    const key = $("apiKey").value.trim();
    if (key) {
      await invoke("set_api_key", { key });
      $("apiKey").value = "";
    }
    await invoke("save_settings", {
      settings: {
        hotkey: $("hotkey").value.trim(),
        model: $("model").value.trim(),
        enabled: $("enabled").checked,
      },
    });
    msg.textContent = "Saved.";
    await refreshKeyState();
  } catch (err) {
    msg.textContent = String(err);
    msg.className = "msg error";
  }
});

$("tryBtn").addEventListener("click", async () => {
  const out = $("tryOut");
  out.className = "out";
  out.textContent = "Fixing…";
  try {
    out.textContent = await invoke("try_fix", { text: $("tryInput").value });
  } catch (err) {
    out.textContent = String(err);
    out.className = "out error";
  }
});

listen("status", (e) => {
  $("status").textContent = e.payload;
});

load();
