import type { Node } from "@tiptap/pm/model";
import { type EditorState, Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";
import { type Editor, Extension } from "@tiptap/react";

import { REMOTE_META } from "./tables";

/**
 * The "/" block menu (design: Defter, T7.8.13): typing "/" at the start of a line or after a
 * space lists the Y4 blocks; arrows, Enter and Esc work it, and so does a press. It only runs the
 * commands the toolbar has, so the page schema is untouched. It is plain DOM, shared by the web
 * editor and the WebView bundle (`editor-web/`); this file imports nothing from React Native.
 */
export const SLASH_BLOCKS = [
  "h1",
  "h2",
  "taskList",
  "bulletList",
  "orderedList",
  "blockquote",
  "codeBlock",
  "table",
] as const;

export type SlashBlock = (typeof SLASH_BLOCKS)[number];
/** `linkItem` opens the app's own picker (B1, V7); it is there only when the host offers it. */
export type SlashKey = SlashBlock | "linkItem";

/** The menu's texts, already translated: the WebView has no i18n of its own. */
export interface SlashLabels {
  menu: string;
  blocks: string;
  app: string;
  empty: string;
  move: string;
  choose: string;
  dismiss: string;
  items: Record<SlashKey, { title: string; hint: string }>;
}

/** The Markdown shortcut that does the same, shown at the end of the row. */
const SHORTCUT: Partial<Record<SlashKey, string>> = {
  h1: "#",
  h2: "##",
  taskList: "[]",
  bulletList: "-",
  orderedList: "1.",
  blockquote: ">",
  codeBlock: "```",
};

const RUN: Record<SlashBlock, (editor: Editor, range: SlashRange) => void> = {
  h1: (e, range) => e.chain().focus().deleteRange(range).setHeading({ level: 1 }).run(),
  h2: (e, range) => e.chain().focus().deleteRange(range).setHeading({ level: 2 }).run(),
  taskList: (e, range) => e.chain().focus().deleteRange(range).toggleTaskList().run(),
  bulletList: (e, range) => e.chain().focus().deleteRange(range).toggleBulletList().run(),
  orderedList: (e, range) => e.chain().focus().deleteRange(range).toggleOrderedList().run(),
  blockquote: (e, range) => e.chain().focus().deleteRange(range).toggleBlockquote().run(),
  codeBlock: (e, range) => e.chain().focus().deleteRange(range).toggleCodeBlock().run(),
  table: (e, range) =>
    e
      .chain()
      .focus()
      .deleteRange(range)
      .insertTable({ rows: 3, cols: 3, withHeaderRow: true })
      .run(),
};

export interface SlashRange {
  from: number;
  to: number;
}

export interface SlashMatch extends SlashRange {
  query: string;
}

/** The "/word" that ends at the cursor, unless it is in code or part of a path or address. */
export function slashMatch(state: EditorState): SlashMatch | null {
  const { selection } = state;
  const { $from } = selection;
  const parent: Node = $from.parent;
  if (!selection.empty || !parent.isTextblock || parent.type.spec.code === true) return null;
  // Leaf nodes (line breaks) count as one character, so offsets stay positions.
  const before = parent.textBetween(0, $from.parentOffset, undefined, "\n");
  const found = /(?:^|\s)\/([\p{L}\p{N}]*)$/u.exec(before);
  if (found === null) return null;
  const query = found[1] ?? "";
  return { from: $from.pos - query.length - 1, to: $from.pos, query };
}

/** Lower case without accents, so "basl" finds "Başlık" and "alinti" finds "Alıntı". */
const fold = (text: string) =>
  text.toLocaleLowerCase("tr").replaceAll("ı", "i").normalize("NFD").replace(/\p{M}/gu, "");

/** The entries whose name (or a word of it) starts with what was typed after "/". */
export function slashEntries(
  query: string,
  labels: Pick<SlashLabels, "items">,
  { inTable, canLinkItem }: { inTable: boolean; canLinkItem: boolean },
): SlashKey[] {
  const needle = fold(query);
  const keys: SlashKey[] = [
    // Y4: no table inside a table.
    ...SLASH_BLOCKS.filter((key) => key !== "table" || !inTable),
    ...(canLinkItem ? (["linkItem"] as const) : []),
  ];
  return keys.filter(
    (key) =>
      needle === "" ||
      key.toLowerCase().startsWith(needle) ||
      fold(labels.items[key].title)
        .split(/\s+/u)
        .some((word) => word.startsWith(needle)),
  );
}

export interface SlashState {
  match: SlashMatch | null;
  index: number;
  /** Where a menu closed with Esc stood: it stays closed until that "/" is gone. */
  dismissed: number | null;
}

type SlashMeta = { type: "dismiss" } | { type: "index"; index: number };

export const slashKey = new PluginKey<SlashState>("slashMenu");

const CLOSED: SlashState = { match: null, index: 0, dismissed: null };

/**
 * Opens on this person's own typing only: moving the cursor next to an old "/", or someone else
 * typing one (Y3), does not.
 */
export function nextSlashState(
  tr: Transaction,
  previous: SlashState,
  state: EditorState,
): SlashState {
  const meta = tr.getMeta(slashKey) as SlashMeta | undefined;
  if (meta?.type === "dismiss") {
    return { ...CLOSED, dismissed: previous.match?.from ?? previous.dismissed };
  }
  if (meta?.type === "index") return { ...previous, index: meta.index };
  const match = slashMatch(state);
  if (match === null) return CLOSED;
  const dismissed = previous.dismissed === null ? null : tr.mapping.map(previous.dismissed, -1);
  if (dismissed === match.from) return { ...CLOSED, dismissed };
  const typed = tr.docChanged && tr.getMeta(REMOTE_META) === undefined;
  if (previous.match === null && !typed) return CLOSED;
  const index = previous.match?.query === match.query ? previous.index : 0;
  return { match, index, dismissed: null };
}

export interface SlashMenuOptions {
  /** Read each time the menu is drawn; `null` keeps it closed. */
  labels: () => SlashLabels | null;
  /** Opens the item picker, or `null` when this person may not link the page (V4). */
  linkItem: () => (() => void) | null;
}

const isTable = (state: EditorState) => {
  const { $from } = state.selection;
  for (let depth = $from.depth; depth > 0; depth -= 1) {
    if ($from.node(depth).type.name === "table") return true;
  }
  return false;
};

/** The open menu, or `null`. */
function openMenu(state: EditorState): { match: SlashMatch; index: number } | null {
  const slash = slashKey.getState(state);
  return slash === undefined || slash.match === null
    ? null
    : { match: slash.match, index: slash.index };
}

const MENU_ID = "slash-menu";

export const SlashMenu = Extension.create<SlashMenuOptions>({
  name: "slashMenu",
  // Before the lists' and tables' own Enter, Tab and arrow keys.
  priority: 1000,
  addOptions() {
    return { labels: () => null, linkItem: () => null };
  },
  addProseMirrorPlugins() {
    const { editor, options } = this;
    const entriesOf = (state: EditorState, query: string) => {
      const labels = options.labels();
      return labels === null
        ? []
        : slashEntries(query, labels, {
            inTable: isTable(state),
            canLinkItem: options.linkItem() !== null,
          });
    };
    const choose = (key: SlashKey) => {
      const match = openMenu(editor.state)?.match;
      if (match === undefined) return;
      const range = { from: match.from, to: match.to };
      if (key === "linkItem") {
        editor.chain().deleteRange(range).run();
        options.linkItem()?.();
      } else {
        RUN[key](editor, range);
      }
    };
    return [
      new Plugin<SlashState>({
        key: slashKey,
        state: {
          init: () => CLOSED,
          apply: (tr, previous, _old, state) => nextSlashState(tr, previous, state),
        },
        props: {
          attributes: (state): Record<string, string> => {
            const slash = openMenu(state);
            if (slash === null) return {};
            const entry = entriesOf(state, slash.match.query)[slash.index];
            return entry === undefined
              ? {}
              : { "aria-controls": MENU_ID, "aria-activedescendant": `${MENU_ID}-${entry}` };
          },
          handleKeyDown: (view, event) => {
            const slash = openMenu(view.state);
            if (slash === null || !view.editable || event.isComposing) return false;
            const send = (meta: SlashMeta) => {
              view.dispatch(view.state.tr.setMeta(slashKey, meta));
            };
            if (event.key === "Escape") {
              send({ type: "dismiss" });
              return true;
            }
            const entries = entriesOf(view.state, slash.match.query);
            if (entries.length === 0) return false;
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              const step = event.key === "ArrowDown" ? 1 : -1;
              send({
                type: "index",
                index: (slash.index + step + entries.length) % entries.length,
              });
              return true;
            }
            if ((event.key === "Enter" && !event.shiftKey) || event.key === "Tab") {
              const entry = entries[slash.index];
              if (entry !== undefined) choose(entry);
              return true;
            }
            return false;
          },
          handleDOMEvents: {
            blur: (view) => {
              if (openMenu(view.state) !== null) {
                view.dispatch(view.state.tr.setMeta(slashKey, { type: "dismiss" }));
              }
              return false;
            },
          },
        },
        view: (view) => {
          const menu = new SlashMenuView(view, entriesOf, options.labels, choose);
          return {
            update: () => {
              menu.draw();
            },
            destroy: () => {
              menu.remove();
            },
          };
        },
      }),
    ];
  },
});

const SVG = "http://www.w3.org/2000/svg";
/** Line art of the design's rows (24-unit grid); the headings are drawn as letters. */
const ICONS: Partial<Record<SlashKey, string>> = {
  taskList: "M4 6l2 2 3-4M4 16l2 2 3-4M13 6h8M13 17h8",
  bulletList: "M9 6h12M9 12h12M9 18h12M4 6h.01M4 12h.01M4 18h.01",
  orderedList: "M10 6h11M10 12h11M10 18h11M4 4v4M3 8h2M3 14h2.5L3 18h2.5",
  blockquote: "M5 5v14M10 8h10M10 13h7",
  codeBlock: "M8 7l-5 5 5 5M16 7l5 5-5 5",
  table: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 10h18M12 4v16",
  linkItem:
    "M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7",
};

function element(tag: string, className: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  // Always text, never markup.
  if (text !== undefined) node.textContent = text;
  return node;
}

class SlashMenuView {
  private readonly root: HTMLElement;
  private drawn = "";

  constructor(
    private readonly view: EditorView,
    private readonly entriesOf: (state: EditorState, query: string) => SlashKey[],
    private readonly labels: () => SlashLabels | null,
    private readonly choose: (key: SlashKey) => void,
  ) {
    this.root = element("div", "slash-menu");
    // A press must not take the cursor out of the page.
    this.root.addEventListener("mousedown", (event) => {
      event.preventDefault();
    });
  }

  remove() {
    this.root.remove();
  }

  draw() {
    const slash = openMenu(this.view.state);
    const labels = this.labels();
    const host = this.view.dom.parentElement;
    if (slash === null || labels === null || host === null || !this.view.editable) {
      this.drawn = "";
      this.root.remove();
      return;
    }
    const entries = this.entriesOf(this.view.state, slash.match.query);
    const signature = `${entries.join(",")}|${String(slash.index)}`;
    if (this.drawn !== signature) {
      this.fill(entries, slash.index, labels);
      this.drawn = signature;
    }
    if (this.root.parentElement !== host) {
      host.style.position = "relative";
      host.appendChild(this.root);
    }
    this.place(host, slash.match.from);
    this.root.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }

  private fill(entries: SlashKey[], index: number, labels: SlashLabels) {
    const list = element("div", "slash-menu-list");
    list.id = MENU_ID;
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-label", labels.menu);
    if (entries.length === 0) list.append(element("p", "slash-menu-empty", labels.empty));
    const blocks = entries.filter((key) => key !== "linkItem");
    if (blocks.length > 0) list.append(element("span", "slash-menu-title", labels.blocks));
    entries.forEach((key, i) => {
      if (key === "linkItem") {
        if (blocks.length > 0) list.append(element("div", "slash-menu-line"));
        list.append(element("span", "slash-menu-title", labels.app));
      }
      list.append(this.row(key, i === index, labels));
    });
    const foot = element("div", "slash-menu-foot");
    foot.setAttribute("aria-hidden", "true");
    for (const [key, text] of [
      ["↑↓", labels.move],
      ["Enter", labels.choose],
      ["Esc", labels.dismiss],
    ] as const) {
      const hint = element("span", "");
      hint.append(element("kbd", "", key), ` ${text}`);
      foot.append(hint);
    }
    this.root.replaceChildren(list, foot);
  }

  private row(key: SlashKey, selected: boolean, labels: SlashLabels): HTMLElement {
    const row = element("div", "slash-menu-row");
    row.id = `${MENU_ID}-${key}`;
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(selected));
    row.addEventListener("click", () => {
      this.choose(key);
    });
    const tile = element("span", `slash-menu-tile slash-menu-tile-${key}`);
    tile.setAttribute("aria-hidden", "true");
    const shape = ICONS[key];
    if (shape === undefined) {
      tile.textContent = key.toUpperCase();
    } else {
      const svg = document.createElementNS(SVG, "svg");
      svg.setAttribute("viewBox", "0 0 24 24");
      const path = document.createElementNS(SVG, "path");
      path.setAttribute("d", shape);
      svg.append(path);
      tile.append(svg);
    }
    const text = element("span", "slash-menu-text");
    const { title, hint } = labels.items[key];
    text.append(element("strong", "", title), element("small", "", hint));
    row.append(tile, text);
    const shortcut = SHORTCUT[key];
    if (shortcut !== undefined) {
      const kbd = element("kbd", "", shortcut);
      kbd.setAttribute("aria-hidden", "true");
      row.append(kbd);
    }
    return row;
  }

  /** Under the "/", or above it when the window ends first; kept inside the editor's width. */
  private place(host: HTMLElement, pos: number) {
    const at = this.view.coordsAtPos(pos);
    const box = host.getBoundingClientRect();
    const height = this.root.offsetHeight;
    const above = at.bottom + 8 + height > window.innerHeight && at.top - 8 - height > 0;
    const top = above ? at.top - box.top - height - 8 : at.bottom - box.top + 8;
    const left = Math.max(0, Math.min(at.left - box.left, box.width - this.root.offsetWidth));
    this.root.style.top = `${String(top)}px`;
    this.root.style.left = `${String(left)}px`;
  }
}

/**
 * The menu's look (design: Defter). Colours are the `--slash-*` variables each host sets from its
 * own theme: the web editor from the app's CSS variables, the WebView from `collab-start`.
 */
export const SLASH_CSS = `
.slash-menu { position: absolute; z-index: 20; width: 340px; max-width: 100%; box-sizing: border-box; padding: 8px; border-radius: 16px; background: var(--slash-bg); color: var(--slash-ink); box-shadow: var(--slash-shadow); font-family: var(--slash-font); font-size: 14px; line-height: 1.3; user-select: none; -webkit-user-select: none; }
.slash-menu-list { display: flex; flex-direction: column; gap: 2px; max-height: 340px; overflow-y: auto; }
.slash-menu-title { padding: 6px 10px; font-size: 12px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--slash-subtle); }
.slash-menu-empty { margin: 0; padding: 10px; color: var(--slash-muted); }
.slash-menu-line { height: 1px; flex: none; margin: 4px 6px; background: var(--slash-border); }
.slash-menu-row { display: flex; flex: none; align-items: center; gap: 12px; min-height: 52px; box-sizing: border-box; padding: 8px 10px; border-radius: 10px; cursor: pointer; transition: background-color 150ms ease-out; }
.slash-menu-row:hover { background: var(--slash-hover); }
.slash-menu-row[aria-selected="true"] { background: var(--slash-selected); }
.slash-menu-tile { display: flex; flex: none; align-items: center; justify-content: center; width: 36px; height: 36px; box-sizing: border-box; border: 1px solid var(--slash-border); border-radius: 9px; background: var(--slash-bg); font-size: 14px; font-weight: 800; }
.slash-menu-tile svg { width: 17px; height: 17px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.slash-menu-tile-linkItem { border: 0; background: var(--slash-link-bg); color: var(--slash-link); }
.slash-menu-text { display: flex; flex: 1; flex-direction: column; min-width: 0; }
.slash-menu-text strong { font-size: 14px; font-weight: 600; }
.slash-menu-text small { font-size: 12px; color: var(--slash-muted); }
.slash-menu kbd { font-family: inherit; font-size: 12px; color: var(--slash-muted); }
.slash-menu-foot { display: flex; gap: 12px; margin-top: 4px; padding: 8px 10px 4px; border-top: 1px solid var(--slash-border); font-size: 12px; color: var(--slash-muted); }
.slash-menu-foot kbd { font-weight: 700; }
@media (prefers-reduced-motion: reduce) { .slash-menu-row { transition: none; } }
`;
