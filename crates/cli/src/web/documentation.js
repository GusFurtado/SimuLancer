"use strict";
// The Documentation page (/documentation): the project's README.md, for everyone who uses the
// model. It opens on the published version, the one the Simulation page runs, so the people who
// decide read the assumptions behind the numbers. Engineers edit it here: saving makes a
// version with only the documentation changed (issue #169).

const DOCS_TEMPLATE = `# Purpose
What question the model answers, and for whom.

## Modeling assumptions
- Why an object or rule is modeled the way it is.

## Business rules
- How the real system decides (priorities, routing, schedules).

## Data
Where the numbers come from, and when they were measured.

## Not modeled
- What was left out, and why it doesn't matter for the question.`;

/** The working copy in the version picker: the last saved version, published or not. */
const WORKING = "working";

const state = {
  project: null,
  version: null,      // a published version's name (v3), or WORKING
  detail: null,       // GET /projects/{id}?version=...
  versions: [],       // published versions, newest first
  modeler: true,
  editing: null,      // null, or { text, html, message }
  status: null,       // { kind, text }
};

const enc = encodeURIComponent;

async function openProject(id, version = null) {
  const me = await ME;
  state.modeler = me.role !== "decider";
  const { ok, data: working } = await api("GET", `projects/${enc(id)}`);
  if (!ok) return projectMissing(document.getElementById("main"), working.error || `The project ${id} can't be opened.`);
  state.versions = [...(working.versions || [])].sort((a, b) => b.number - a.number);
  // The published version by default; the working copy before anything is published.
  state.version = version || (state.versions.length ? state.versions[0].name : WORKING);
  if (!state.modeler && state.version === WORKING) {
    return projectMissing(document.getElementById("main"), `${working.name} isn't published yet.`);
  }
  if (state.version === WORKING) state.detail = working;
  else {
    const { ok: found, data } = await api("GET", `projects/${enc(id)}?version=${enc(state.version)}`);
    if (!found) return projectMissing(document.getElementById("main"), data.error || `Version ${state.version} can't be opened.`);
    state.detail = data;
  }
  state.project = id;
  showProjectName(working.name || id, PAGES.documentation);
  render();
}

// --- rendering ---------------------------------------------------------------------------------

function render() {
  const d = state.detail;
  const main = document.getElementById("main");
  const e = state.editing;
  main.replaceChildren(...[
    el("div", { class: "head" },
      el("div", { class: "titles" },
        el("h2", {}, d.name || state.project),
        el("p", {}, d.description || ""))),
    toolbar(),
    state.status ? el("div", { class: `status ${state.status.kind === "ok" ? "ok" : ""}` }, state.status.text) : null,
    e ? editor() : view(),
  ].filter(Boolean));
  if (e) {
    const box = document.getElementById("doc-text");
    if (box && document.activeElement !== box && e.focus) { box.focus(); e.focus = false; }
  }
}

/** Which version is shown, and Edit for engineers on the working copy. */
function toolbar() {
  const options = [
    ...state.versions.map((v, i) => [v.name, `${v.name}${i === 0 ? " (published)" : ""} · ${v.message}`]),
    ...(state.modeler ? [[WORKING, "Working copy (the last saved version)"]] : []),
  ];
  const editable = state.modeler && state.version === WORKING && !state.editing;
  return el("div", { class: "doc-bar" },
    el("label", { class: "doc-version" }, "Version",
      el("select", { id: "doc-version", disabled: state.editing ? true : null, onchange: ev => { state.status = null; openProject(state.project, ev.target.value); } },
        ...options.map(([value, text]) => el("option", { value, selected: value === state.version || null }, text)))),
    editable ? el("button", { id: "doc-edit", onclick: startEditing }, pencil(), state.detail.documentation ? "Edit" : "Write the documentation") : null,
    state.modeler && state.version !== WORKING && !state.editing
      ? el("button", { class: "link", id: "doc-to-working", onclick: () => { state.status = null; openProject(state.project, WORKING); } }, "Edit the working copy…")
      : null,
    el("span", { class: "hint" }, state.version === WORKING
      ? "README.md in the project, as last saved. Publish it from the Modeling page for everyone."
      : "README.md in the project, as published: what the Simulation page runs."));
}

function view() {
  const html = state.detail.documentation_html || "";
  if (html) return fillMarkdown(el("div", { class: "card markdown", id: "doc-view" }), html);
  return el("div", { class: "card doc-empty", id: "doc-view" },
    el("p", {}, state.modeler
      ? "No documentation yet. Write down what the model can't say for itself, for whoever works on it next and whoever decides with it:"
      : "This version has no documentation yet."),
    state.modeler ? el("ul", {},
      el("li", {}, "the question it answers;"),
      el("li", {}, "modeling assumptions: why something is modeled the way it is;"),
      el("li", {}, "business rules: priorities, routing, schedules;"),
      el("li", {}, "where the data comes from, and what's left out.")) : null);
}

function editor() {
  const e = state.editing;
  const changed = e.text !== (state.detail.documentation || "");
  return el("div", {},
    el("div", { class: "doc-edit" },
      el("div", { class: "doc-source" },
        el("textarea", {
          id: "doc-text", "aria-label": "Documentation, in Markdown", spellcheck: "true", placeholder: DOCS_TEMPLATE,
          oninput: ev => { e.text = ev.target.value; preview(); },
        }, e.text),
        el("p", { class: "hint" }, "Markdown: ", el("code", {}, "# Heading"), " ", el("code", {}, "**bold**"), " ",
          el("code", {}, "- list"), " ", el("code", {}, "[link](https://…)"), " ", el("code", {}, "| table |"))),
      fillMarkdown(el("div", { class: "card markdown", id: "doc-preview", "aria-label": "Preview" }), e.html)),
    el("div", { class: "actions doc-save" },
      el("input", { id: "doc-message", placeholder: "What changed? (e.g. Explained the night shift)", value: e.message, "aria-label": "Version message",
        oninput: ev => { e.message = ev.target.value; } }),
      el("button", { class: "primary", id: "doc-save", disabled: changed ? null : true, onclick: save }, "Save version"),
      el("button", { id: "doc-cancel", onclick: () => { state.editing = null; render(); } }, changed ? "Discard changes" : "Done"),
      el("span", { class: "hint", style: "margin: 0" }, "Saving makes a version with only the documentation changed.")));
}

// --- editing -----------------------------------------------------------------------------------

function startEditing() {
  const text = state.detail.documentation || "";
  state.editing = { text, html: state.detail.documentation_html || "", message: "", focus: true };
  state.status = null;
  render();
}

/** The preview, rendered by the server (so it's the same Markdown everywhere), while typing. */
const preview = debounce(async () => {
  const e = state.editing;
  if (!e) return;
  const { ok, data } = await api("POST", `projects/${enc(state.project)}/check`, { documentation: e.text });
  if (!ok || state.editing !== e) return;
  e.html = data.documentation_html || "";
  fillMarkdown(document.getElementById("doc-preview"), e.html);
  const save = document.getElementById("doc-save");
  if (save) save.disabled = e.text === (state.detail.documentation || "");
  const cancel = document.getElementById("doc-cancel");
  if (cancel) cancel.textContent = e.text === (state.detail.documentation || "") ? "Done" : "Discard changes";
}, 200);

async function save() {
  const e = state.editing;
  const message = e.message.trim() || "Updated the documentation";
  const { ok, data } = await api("POST", `projects/${enc(state.project)}/save`, { documentation: e.text, message });
  if (!ok) {
    state.status = { kind: "error", text: data.error || "Couldn't save." };
    return render();
  }
  state.editing = null;
  state.status = { kind: "ok", text: `Saved: ${data.saved.message}. Publish it from the Modeling page to show it to everyone.` };
  await openProject(state.project, WORKING);
}

// --- helpers -----------------------------------------------------------------------------------

/** Puts the server-rendered Markdown (already made safe) in `node`; links open in a new tab. */
function fillMarkdown(node, html) {
  if (!node) return node;
  node.innerHTML = html || '<p class="hint">Nothing to show yet.</p>';
  for (const a of node.querySelectorAll("a[href]")) {
    if (a.getAttribute("href").startsWith("#")) continue;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
  }
  return node;
}

function pencil() {
  return svg("svg", { class: "icon", viewBox: "0 0 24 24", "aria-hidden": "true" },
    svg("path", { d: "M4 20h4L19 9l-4-4L4 16v4z" }), svg("path", { d: "M13.5 6.5l4 4" }));
}

// Leaving with unsaved documentation asks first, as the Modeling page does.
window.addEventListener("beforeunload", e => {
  if (state.editing && state.editing.text !== (state.detail?.documentation || "")) {
    e.preventDefault();
    e.returnValue = "";
  }
});

// --- start -------------------------------------------------------------------------------------

state.project = pageProject();
if (state.project) openProject(state.project, new URLSearchParams(location.search).get("version"));
