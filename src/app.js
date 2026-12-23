"use strict";
/* ===== Common progress status window (2026-12-23, all Bufflo/OMA apps) =====
   Fixed cute panel: job name, current item, % + bar, done/total count,
   elapsed time. Completion stays with a Close button (auto-hides after 8s);
   errors stay until closed. Unknown total = animated indeterminate bar,
   never a fake %. Background jobs (folder-size calc, auto index refresh)
   never overwrite a foreground job or a completion/error notice. */
const OMAProgress = (() => {
  let box = null, cur = null, bg = null, tick = null, autoHide = null;
  const ko = () => (document.documentElement.lang || "").startsWith("ko");
  const L = () => ko()
    ? { done: "완료 ✔", error: "오류", close: "닫기", elapsed: "경과", working: "작업 중…" }
    : { done: "Done ✔", error: "Error", close: "Close", elapsed: "elapsed", working: "Working…" };
  function ensure() {
    if (box) return box;
    box = document.createElement("div");
    box.className = "oma-prog"; box.hidden = true;
    box.setAttribute("role", "status"); box.setAttribute("aria-live", "polite");
    box.innerHTML = '<div class="oma-prog-head"><span class="oma-prog-title"></span>' +
      '<button type="button" class="oma-prog-close"></button></div>' +
      '<div class="oma-prog-current"></div>' +
      '<div class="oma-prog-bar"><div class="oma-prog-fill"></div></div>' +
      '<div class="oma-prog-meta"></div>';
    box.querySelector(".oma-prog-close").onclick = () => dismiss();
    document.body.appendChild(box);
    return box;
  }
  const fmtElapsed = (ms) => {
    const s = Math.max(0, Math.round(ms / 1000));
    return s < 60 ? s + "s" : Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
  };
  function render() {
    if (!cur) { if (box) box.hidden = true; return; }
    ensure(); box.hidden = false;
    box.className = "oma-prog" + (cur.mode === "done" ? " is-done" : cur.mode === "error" ? " is-error" : "");
    box.querySelector(".oma-prog-title").textContent =
      (cur.mode === "done" ? L().done + " · " : cur.mode === "error" ? L().error + " · " : "") + cur.title;
    box.querySelector(".oma-prog-current").textContent = cur.current || "";
    const fill = box.querySelector(".oma-prog-fill");
    const pct = cur.mode === "done" ? 100
      : (cur.total > 0 && cur.done != null) ? Math.min(100, Math.round(cur.done * 100 / cur.total)) : null;
    fill.className = "oma-prog-fill" + (pct == null && cur.mode === "run" ? " indeterminate" : "");
    fill.style.width = pct == null ? "" : pct + "%";
    const parts = [];
    if (cur.total > 0) parts.push((cur.done || 0) + " / " + cur.total);
    else if (cur.done != null && cur.done > 0) parts.push(String(cur.done));
    if (pct != null && cur.mode === "run") parts.push(pct + "%");
    if (cur.mode === "run") parts.push(L().working);
    parts.push(L().elapsed + " " + fmtElapsed((cur.finishedAt || Date.now()) - cur.startedAt));
    box.querySelector(".oma-prog-meta").textContent = parts.join(" · ");
    const btn = box.querySelector(".oma-prog-close");
    btn.textContent = "✕ " + L().close;
    btn.hidden = cur.mode === "run";
  }
  function armTick() {
    if (tick) return;
    tick = setInterval(() => { if (cur && cur.mode === "run") render(); }, 500);
  }
  function dismiss() {
    cur = null; clearTimeout(autoHide);
    if (bg && bg.mode === "run") { cur = bg; bg = null; }
    render();
  }
  function finish(job, mode, msg) {
    job.mode = mode; job.finishedAt = Date.now();
    if (msg) job.current = String(msg);
    if (mode === "done" && job.total > 0) job.done = job.total;
    if (bg === job) bg = null;
    if (cur === job) {
      render(); clearTimeout(autoHide);
      if (mode === "done") autoHide = setTimeout(dismiss, 8000);
    } else if (!cur) { cur = job; finish(job, mode, msg); }
    // else: a foreground notice is showing; this background result is
    // dropped rather than overwriting it (status bar still has the text).
  }
  function start(title, opts = {}) {
    const job = { title: String(title || ""), current: opts.current || "",
      done: opts.done != null ? opts.done : (opts.total > 0 ? 0 : null),
      total: opts.total || 0, mode: "run", startedAt: Date.now(), finishedAt: 0,
      background: !!opts.background };
    if (job.background && cur) { bg = job; }
    else { cur = job; clearTimeout(autoHide); render(); }
    armTick();
    return {
      update(done, total, current) {
        if (done != null) job.done = done;
        if (total != null) job.total = total;
        if (current != null) job.current = String(current);
        if (cur === job) render();
      },
      setTitle(t2) { job.title = String(t2); if (cur === job) render(); },
      done(msg) { finish(job, "done", msg); },
      error(msg) { finish(job, "error", msg); },
      hide() { if (bg === job) bg = null; if (cur === job) dismiss(); },
    };
  }
  async function wrap(title, fn, opts = {}) {
    const h = start(title, opts);
    try {
      const r = await fn(h);
      h.done(typeof opts.doneMsg === "function" ? opts.doneMsg(r) : opts.doneMsg);
      return r;
    } catch (e) { h.error(String(e)); throw e; }
  }
  return { start, wrap,
    update(d, t2, c) { if (cur && cur.mode === "run") { if (d != null) cur.done = d; if (t2 != null) cur.total = t2; if (c != null) cur.current = String(c); render(); } },
    done(msg) { if (cur) finish(cur, "done", msg); else { const h = start(msg || L().done); h.done(msg); } },
    error(msg) { if (cur) finish(cur, "error", msg); else { const h = start(L().error); h.error(msg); } },
    hide() { dismiss(); },
    isRunning() { return !!(cur && cur.mode === "run"); } };
})();
const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;
const DEMO = !invoke;

const THEMES = ["caramel","black","dark-green","navy","dark-gray","light-gray","slate","beige-pink","lavender","clean-white"];

const I18N = {
  en: { pathPh:"File or folder path — drag & drop also works", add:"Add", subfolders:"Include subfolders",
    removeSel:"Remove selected", clear:"Clear list", rules:"Rename rules", addText:"Add text", prefix:"Prefix",
    suffix:"Suffix", replace:"Find & replace", find:"Find", replaceWith:"Replace with", numbering:"Numbering",
    digits:"Digits", start:"Start", step:"Step", position:"Position", posSuffix:"After name", posPrefix:"Before name",
    separator:"Separator", date:"Add date (modified)", dateFormat:"Format", caseExt:"Case & extension", caseMode:"Case",
    caseNone:"Keep", caseLower:"lowercase", caseUpper:"UPPERCASE", caseTitle:"Title Case", extension:"New extension",
    extPh:"empty = keep", apply:"Rename", undo:"Undo last",
    hint:"Nothing changes until you press Rename. Conflicts are skipped.",
    oldName:"Original name", newName:"New name", folder:"Folder", status:"Status",
    empty:"Add files or a folder, or drag & drop them here.",
    stChanged:"will rename", stSame:"unchanged", stConflict:"conflict", stError:"error",
    summary:(t,c,x)=>`${t} item(s) · ${c} to rename · ${x} conflict(s)`,
    renaming:"Renaming…", undoing:"Undoing…", done:(d,f)=>`Done: ${d} renamed${f?`, ${f} failed`:""}`,
    undoDone:(d,f)=>`Undo done: ${d} restored${f?`, ${f} failed`:""}`,
    nothing:"Nothing to rename (no changes, or all conflicts).", noUndo:"No batch to undo." },
  ko: { pathPh:"파일 또는 폴더 경로 — 끌어다 놓아도 돼요", add:"추가", subfolders:"하위 폴더 포함",
    removeSel:"선택 제거", clear:"목록 비우기", rules:"이름 규칙", addText:"글자 붙이기", prefix:"앞에",
    suffix:"뒤에", replace:"찾기·바꾸기", find:"찾기", replaceWith:"바꿀 글자", numbering:"번호 붙이기",
    digits:"자리수", start:"시작", step:"증가", position:"위치", posSuffix:"이름 뒤", posPrefix:"이름 앞",
    separator:"구분자", date:"날짜 붙이기 (수정일)", dateFormat:"형식", caseExt:"대소문자·확장자", caseMode:"대소문자",
    caseNone:"그대로", caseLower:"소문자", caseUpper:"대문자", caseTitle:"첫 글자만 대문자", extension:"새 확장자",
    extPh:"비우면 유지", apply:"이름 변경 실행", undo:"마지막 되돌리기",
    hint:"실행 버튼을 누르기 전에는 아무것도 바뀌지 않아요. 충돌 항목은 건너뜁니다.",
    oldName:"원래 이름", newName:"새 이름", folder:"폴더", status:"상태",
    empty:"파일이나 폴더를 추가하거나 끌어다 놓으세요.",
    stChanged:"변경 예정", stSame:"그대로", stConflict:"충돌", stError:"오류",
    summary:(t,c,x)=>`전체 ${t}개 · 변경 ${c}개 · 충돌 ${x}개`,
    renaming:"이름 변경 중…", undoing:"되돌리는 중…", done:(d,f)=>`완료: ${d}개 변경${f?`, ${f}개 실패`:""}`,
    undoDone:(d,f)=>`되돌리기 완료: ${d}개 복원${f?`, ${f}개 실패`:""}`,
    nothing:"변경할 항목이 없어요 (변경 없음 또는 전부 충돌).", noUndo:"되돌릴 작업이 없어요." },
};

let lang = "en";
let entries = [];
let rows = [];
const $ = (id) => document.getElementById(id);
const t = () => I18N[lang] || I18N.en;

function readRules() {
  return {
    prefix: $("rPrefix").value, suffix: $("rSuffix").value,
    find: $("rFind").value, replace: $("rReplace").value,
    numbering: $("rNumbering").checked,
    number_digits: parseInt($("rDigits").value || "3", 10),
    number_start: parseInt($("rStart").value || "1", 10),
    number_step: parseInt($("rStep").value || "1", 10),
    number_position: $("rNumberPos").value, number_separator: $("rNumberSep").value,
    date: $("rDate").checked, date_format: $("rDateFormat").value || "%Y-%m-%d",
    date_position: $("rDatePos").value, date_separator: $("rDateSep").value,
    case_mode: $("rCase").value, extension: $("rExtension").value,
  };
}

// Demo-only preview mirror (real preview is computed in Rust core)
function demoPreview() {
  const r = readRules();
  rows = entries.map((e, i) => {
    const dot = e.is_dir ? -1 : e.name.lastIndexOf(".");
    let stem = dot > 0 ? e.name.slice(0, dot) : e.name;
    let ext = dot > 0 ? e.name.slice(dot + 1) : "";
    if (r.find) stem = stem.split(r.find).join(r.replace);
    if (r.case_mode === "lower") stem = stem.toLowerCase();
    if (r.case_mode === "upper") stem = stem.toUpperCase();
    let name = r.prefix + stem + r.suffix;
    if (r.date) name = r.date_position === "suffix" ? name + r.date_separator + "2026-12-22" : "2026-12-22" + r.date_separator + name;
    if (r.numbering) {
      const num = String(r.number_start + r.number_step * i).padStart(Math.max(1, r.number_digits), "0");
      name = r.number_position === "prefix" ? num + r.number_separator + name : name + r.number_separator + num;
    }
    const newExt = e.is_dir ? "" : (r.extension.trim() ? r.extension.trim().replace(/^\./, "") : ext);
    const newName = newExt ? name + "." + newExt : name;
    return { old_path: e.path, new_path: e.folder + "/" + newName, old_name: e.name, new_name: newName,
             folder: e.folder, is_dir: e.is_dir, changed: newName !== e.name, conflict: false, error: "" };
  });
  const counts = {};
  rows.forEach(r => { if (r.changed) counts[r.new_path] = (counts[r.new_path] || 0) + 1; });
  rows.forEach(r => { if (r.changed && counts[r.new_path] > 1) { r.conflict = true; r.error = "duplicate target"; } });
}

async function refreshPreview() {
  if (DEMO) { demoPreview(); }
  else { rows = await invoke("preview_cmd", { entries, rules: readRules() }); }
  render();
}

function render() {
  const tb = $("rows");
  tb.innerHTML = "";
  let changed = 0, conflicts = 0;
  rows.forEach((r, i) => {
    if (r.changed && !r.conflict && !r.error) changed++;
    if (r.conflict || r.error) conflicts++;
    const tr = document.createElement("tr");
    if (r.conflict || r.error) tr.className = "conflict";
    else if (r.changed) tr.className = "changed";
    const status = r.error ? `${t().stError}: ${r.error}` : r.conflict ? t().stConflict : r.changed ? t().stChanged : t().stSame;
    tr.innerHTML = `<td><input type="checkbox" class="row-check" data-i="${i}"></td>
      <td>${esc(r.old_name)}${r.is_dir ? " 📁" : ""}</td>
      <td class="new">${esc(r.new_name)}</td>
      <td class="folder">${esc(r.folder)}</td>
      <td class="status">${esc(status)}</td>`;
    tb.appendChild(tr);
  });
  $("empty").style.display = rows.length ? "none" : "block";
  $("status").textContent = t().summary(rows.length, changed, conflicts);
  $("applyBtn").disabled = changed === 0;
}

function esc(s) {
  return String(s).replace(/[&<>"']/g, c => ({ "&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;" }[c]));
}

async function addPaths(paths) {
  if (!paths.length) return;
  const prog = OMAProgress.start(lang === "ko" ? "파일/폴더 추가 중…" : "Adding files/folders…",
    { total: paths.length, current: paths.join("\n") });
  try {
  if (DEMO) {
    entries = entries.concat(paths.map(p => ({
      path: p, name: p.split("/").pop(), folder: p.slice(0, p.lastIndexOf("/")) || "/", is_dir: false })));
  } else {
    const added = await invoke("add_paths", { paths, includeSubfolders: $("subfolders").checked });
    const seen = new Set(entries.map(e => e.path));
    entries = entries.concat(added.filter(e => !seen.has(e.path)));
  }
  await refreshPreview();
  prog.done(`${entries.length} ${lang === "ko" ? "개" : "item(s)"}`);
  } catch (e) { prog.error(String(e)); $("status").textContent = String(e); }
}

let progStartedAt = 0, progTimer = null, progLast = "";
function progElapsed() {
  const s = Math.max(0, Math.round((Date.now() - progStartedAt) / 1000));
  return (lang === "ko" ? "경과 " : "elapsed ") +
    (s < 60 ? s + "s" : Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0"));
}
function showProgress(title, total, indeterminate) {
  progStartedAt = Date.now(); progLast = total ? `0 / ${total} (0%)` : "";
  $("progressTitle").textContent = title;
  const fill = $("progressFill");
  fill.classList.toggle("indeterminate", !total || !!indeterminate);
  fill.style.width = (total && !indeterminate) ? "0%" : "";
  $("progressText").textContent = (total ? `0 / ${total} (0%) · ` : "") + progElapsed();
  $("progressClose").hidden = true;
  $("progressModal").hidden = false;
  clearInterval(progTimer);
  progTimer = setInterval(() => {
    if (!$("progressModal").hidden && $("progressClose").hidden)
      $("progressText").textContent = progLast + (progLast ? " · " : "") + progElapsed();
  }, 500);
}
function updateProgress(done, total, name) {
  const fill = $("progressFill");
  fill.classList.remove("indeterminate");
  const pct = total ? Math.round(done * 100 / total) : 0;
  fill.style.width = pct + "%";
  progLast = `${done} / ${total} (${pct}%) — ${name}`;
  $("progressText").textContent = progLast + " · " + progElapsed();
}
function finishProgress(text, isError) {
  clearInterval(progTimer);
  const fill = $("progressFill");
  fill.classList.remove("indeterminate");
  fill.style.width = "100%";
  $("progressTitle").textContent = isError
    ? (lang === "ko" ? "오류" : "Error") : (lang === "ko" ? "완료 ✔" : "Done ✔");
  $("progressText").textContent = text + "\n" + progElapsed();
  $("progressClose").hidden = false;
}

async function applyRename() {
  const todo = rows.filter(r => r.changed && !r.conflict && !r.error);
  if (!todo.length) { $("status").textContent = t().nothing; return; }
  showProgress(t().renaming, todo.length);
  if (DEMO) {
    let i = 0;
    const timer = setInterval(() => {
      i++; updateProgress(i, todo.length, todo[i - 1].new_name);
      if (i >= todo.length) { clearInterval(timer); finishProgress(t().done(todo.length, 0)); }
    }, 120);
    return;
  }
  let res;
  try { res = await invoke("apply_cmd", { rows }); }
  catch (e) { finishProgress(String(e), true); return; }
  finishProgress(t().done(res.done, res.failed) + (res.errors.length ? "\n" + res.errors.join("\n") : ""),
    res.failed > 0);
  // reflect new names in the list
  const renamed = new Map(res.pairs);
  entries = entries.map(e => renamed.has(e.path)
    ? { ...e, path: renamed.get(e.path), name: renamed.get(e.path).split("/").pop() } : e);
  await refreshPreview();
  await refreshUndo();
}

async function undoLast() {
  if (DEMO) { $("status").textContent = t().noUndo; return; }
  const n = await invoke("undo_status");
  if (!n) { $("status").textContent = t().noUndo; return; }
  showProgress(t().undoing, n, true);
  let res;
  try { res = await invoke("undo_cmd"); }
  catch (e) { finishProgress(String(e), true); return; }
  finishProgress(t().undoDone(res.done, res.failed) + (res.errors.length ? "\n" + res.errors.join("\n") : ""),
    res.failed > 0);
  await refreshUndo();
}

async function refreshUndo() {
  if (DEMO) { $("undoBtn").disabled = true; return; }
  $("undoBtn").disabled = (await invoke("undo_status")) === 0;
}

function applyLang() {
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t()[el.dataset.i18n] || el.textContent; });
  document.querySelectorAll("[data-i18n-ph]").forEach(el => { el.placeholder = t()[el.dataset.i18nPh] || el.placeholder; });
  render();
}

async function saveSettings() {
  if (DEMO) return;
  await invoke("save_settings", { settings: {
    theme: document.documentElement.dataset.theme, lang, include_subfolders: $("subfolders").checked } });
}

async function init() {
  const themeSel = $("themeSel");
  THEMES.forEach(name => {
    const o = document.createElement("option");
    o.value = name; o.textContent = name; themeSel.appendChild(o);
  });
  if (DEMO) {
    $("demoBadge").hidden = false;
    entries = [
      { path: "/home/z/Pictures/IMG_0001.JPG", name: "IMG_0001.JPG", folder: "/home/z/Pictures", is_dir: false },
      { path: "/home/z/Pictures/IMG_0002.JPG", name: "IMG_0002.JPG", folder: "/home/z/Pictures", is_dir: false },
      { path: "/home/z/Pictures/IMG_0003.JPG", name: "IMG_0003.JPG", folder: "/home/z/Pictures", is_dir: false },
      { path: "/home/z/Documents/report final.docx", name: "report final.docx", folder: "/home/z/Documents", is_dir: false },
      { path: "/home/z/Music/old song.mp3", name: "old song.mp3", folder: "/home/z/Music", is_dir: false },
    ];
    $("rPrefix").value = "trip-";
    $("rNumbering").checked = true;
  } else {
    const s = await invoke("get_settings");
    document.documentElement.dataset.theme = s.theme || "caramel";
    themeSel.value = s.theme || "caramel";
    lang = s.lang || "en";
    $("langSel").value = lang;
    $("subfolders").checked = !!s.include_subfolders;
    if (listen) {
      await listen("rename-progress", e => updateProgress(e.payload.done, e.payload.total, e.payload.name));
      await listen("tauri://drag-drop", e => addPaths(e.payload.paths || []));
      await listen("tauri://drag-enter", () => document.body.classList.add("dragover"));
      await listen("tauri://drag-leave", () => document.body.classList.remove("dragover"));
    }
  }
  themeSel.onchange = () => { document.documentElement.dataset.theme = themeSel.value; saveSettings(); };
  $("langSel").onchange = () => { lang = $("langSel").value; applyLang(); saveSettings(); };
  $("subfolders").onchange = saveSettings;
  $("addBtn").onclick = () => {
    const v = $("pathInput").value.trim();
    if (v) { addPaths(v.split("\n").map(s => s.trim()).filter(Boolean)); $("pathInput").value = ""; }
  };
  $("pathInput").onkeydown = e => { if (e.key === "Enter") $("addBtn").click(); };
  $("clearBtn").onclick = () => { entries = []; rows = []; render(); };
  $("removeBtn").onclick = () => {
    const checked = new Set([...document.querySelectorAll(".row-check:checked")].map(c => parseInt(c.dataset.i, 10)));
    entries = entries.filter((_, i) => !checked.has(i));
    refreshPreview();
  };
  $("checkAll").onchange = e => document.querySelectorAll(".row-check").forEach(c => { c.checked = e.target.checked; });
  document.querySelectorAll(".rules input, .rules select").forEach(el => {
    el.addEventListener("input", refreshPreview);
    el.addEventListener("change", refreshPreview);
  });
  $("applyBtn").onclick = applyRename;
  $("undoBtn").onclick = undoLast;
  $("progressClose").onclick = () => { $("progressModal").hidden = true; };
  applyLang();
  await refreshPreview();
  await refreshUndo();
}

init();
