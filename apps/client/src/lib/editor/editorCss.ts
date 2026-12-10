/**
 * Theme colours for the editable area, the Y4 blocks and live cursors (TipTap ships none). Theme
 * colours are space-separated triples ("129 140 248"), so a translucent one is written
 * `rgb(var(--color-x) / 0.2)`; `rgba(var(--color-x), 0.2)` is invalid and silently drawn as nothing.
 */
export const EDITOR_CSS = `
.collab-editor .ProseMirror { outline: none; min-height: 240px; line-height: 1.5; color: rgb(var(--color-foreground)); }
.collab-editor .ProseMirror p { margin: 0 0 8px; }
.collab-editor .ProseMirror h1 { font-size: 1.6em; font-weight: 700; margin: 12px 0 8px; }
.collab-editor .ProseMirror h2 { font-size: 1.35em; font-weight: 700; margin: 12px 0 8px; }
.collab-editor .ProseMirror h3 { font-size: 1.15em; font-weight: 700; margin: 10px 0 6px; }
.collab-editor .ProseMirror ul { list-style: disc; padding-left: 1.4em; }
.collab-editor .ProseMirror ol { list-style: decimal; padding-left: 1.4em; }
.collab-editor .ProseMirror ul[data-type="taskList"] { list-style: none; padding-left: 0.2em; }
.collab-editor .ProseMirror ul[data-type="taskList"] li { display: flex; gap: 8px; align-items: flex-start; }
.collab-editor .ProseMirror ul[data-type="taskList"] li > label { display: flex; align-items: center; height: 1.5em; flex-shrink: 0; user-select: none; }
.collab-editor .ProseMirror ul[data-type="taskList"] input[type="checkbox"] { appearance: none; margin: 0; width: 16px; height: 16px; border: 1.5px solid rgb(var(--color-foreground) / 0.4); border-radius: 4px; background: rgb(var(--color-surface)); display: grid; place-content: center; cursor: pointer; }
.collab-editor .ProseMirror ul[data-type="taskList"] input[type="checkbox"]:checked { background: rgb(var(--color-primary)); border-color: rgb(var(--color-primary)); }
.collab-editor .ProseMirror ul[data-type="taskList"] input[type="checkbox"]:checked::after { content: ""; width: 4px; height: 8px; margin-top: -2px; border: solid rgb(var(--color-primary-foreground)); border-width: 0 2px 2px 0; transform: rotate(45deg); }
.collab-editor .ProseMirror ul[data-type="taskList"] input[type="checkbox"]:focus-visible { outline: 2px solid rgb(var(--color-primary)); outline-offset: 1px; }
.collab-editor .ProseMirror ul[data-type="taskList"] li[data-checked="true"] > div { opacity: 0.6; text-decoration: line-through; }
.collab-editor .ProseMirror ul[data-type="taskList"] li > div { flex: 1; }
.collab-editor .ProseMirror blockquote { border-left: 3px solid rgba(127,127,127,0.5); padding-left: 12px; opacity: 0.85; }
.collab-editor .ProseMirror pre { background: rgba(127,127,127,0.15); border-radius: 6px; padding: 10px 12px; font-family: ui-monospace, monospace; white-space: pre-wrap; }
.collab-editor .ProseMirror code { font-family: ui-monospace, monospace; }
.collab-editor .ProseMirror table { border-collapse: collapse; margin: 8px 0; width: 100%; table-layout: fixed; }
.collab-editor .ProseMirror td, .collab-editor .ProseMirror th { border: 1px solid rgba(127,127,127,0.45); padding: 4px 8px; vertical-align: top; min-width: 60px; overflow-wrap: anywhere; word-break: break-word; white-space: pre-wrap; }
.collab-editor .ProseMirror th { font-weight: 600; background: rgba(127,127,127,0.12); }
.collab-editor[data-readonly="true"] .ProseMirror { opacity: 0.6; }
.collab-toolbar button { display: inline-flex; align-items: center; justify-content: center; min-width: 32px; min-height: 32px; border: 1px solid transparent; border-radius: 6px; padding: 2px 6px; font-size: 13px; color: rgb(var(--color-foreground)); background: transparent; cursor: pointer; }
.collab-toolbar button[aria-pressed="true"] { background: rgb(var(--color-primary) / 0.16); border-color: rgb(var(--color-primary) / 0.45); color: rgb(var(--color-primary)); }
.collab-toolbar button:focus-visible { outline: 2px solid rgb(var(--color-primary)); outline-offset: 1px; }
.collab-toolbar .collab-toolbar-sep { width: 1px; align-self: stretch; margin: 4px 2px; background: rgba(127,127,127,0.3); }
.collab-toolbar button:disabled { opacity: 0.4; cursor: default; }
.collab-editor .page-embed { margin: 8px 0; }
.collab-editor .page-embed iframe { width: 100%; min-height: 200px; aspect-ratio: 16 / 9; border: 0; border-radius: 8px; }
.collab-editor .page-embed[data-embed="spotify"] iframe, .collab-editor .page-embed[data-embed="soundcloud"] iframe { aspect-ratio: auto; height: 160px; min-height: 0; }
.collab-editor .page-link-card { display: flex; gap: 12px; margin: 8px 0; padding: 10px 12px; border: 1px solid rgba(127,127,127,0.4); border-radius: 8px; text-decoration: none; color: inherit; }
.collab-editor .page-link-card img { width: 96px; height: 64px; object-fit: cover; border-radius: 6px; }
.collab-editor .page-link-card span { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.collab-editor .page-link-card small { opacity: 0.7; }
.collab-link-form { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
.collab-link-form input { flex: 1; min-width: 200px; border: 1px solid rgba(127,127,127,0.4); border-radius: 6px; padding: 4px 8px; background: transparent; color: rgb(var(--color-foreground)); }
.collaboration-carets__caret {
  position: relative; margin-left: -1px; margin-right: -1px; border-left: 1px solid;
  border-right: 1px solid; word-break: normal; pointer-events: none;
}
.collaboration-carets__label {
  position: absolute; top: -1.4em; left: -1px; padding: 0 4px; border-radius: 3px 3px 3px 0;
  font-size: 11px; font-weight: 600; line-height: normal; white-space: nowrap;
  color: #fff; user-select: none; pointer-events: none;
}
`;
