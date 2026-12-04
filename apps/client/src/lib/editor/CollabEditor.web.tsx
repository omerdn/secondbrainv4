import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import { useApi } from "@secondbrain/api-client/react";
import { Icon, type IconMeaning } from "@secondbrain/ui";
import { type Editor, EditorContent, useEditor, useEditorState } from "@tiptap/react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { WebsocketProvider } from "y-websocket";
import * as Y from "yjs";

import {
  type CollabEditorProps,
  type CollabStatus,
  collabServerUrl,
  cursorColor,
  PAGE_FIELD,
  type Presence,
  presentPeople,
} from "./collab";
import { previewNode } from "./embeds";
import { pageExtensions } from "./schema";

/** Theme colours for the editable area, the Y4 blocks and live cursors (TipTap ships none). */
const EDITOR_CSS = `
.collab-editor .ProseMirror { outline: none; min-height: 240px; color: rgb(var(--color-foreground)); }
.collab-editor .ProseMirror p { margin: 0 0 8px; }
.collab-editor .ProseMirror h1 { font-size: 1.6em; font-weight: 700; margin: 12px 0 8px; }
.collab-editor .ProseMirror h2 { font-size: 1.35em; font-weight: 700; margin: 12px 0 8px; }
.collab-editor .ProseMirror h3 { font-size: 1.15em; font-weight: 700; margin: 10px 0 6px; }
.collab-editor .ProseMirror ul { list-style: disc; padding-left: 1.4em; }
.collab-editor .ProseMirror ol { list-style: decimal; padding-left: 1.4em; }
.collab-editor .ProseMirror ul[data-type="taskList"] { list-style: none; padding-left: 0.2em; }
.collab-editor .ProseMirror ul[data-type="taskList"] li { display: flex; gap: 8px; align-items: flex-start; }
.collab-editor .ProseMirror ul[data-type="taskList"] li > div { flex: 1; }
.collab-editor .ProseMirror blockquote { border-left: 3px solid rgba(127,127,127,0.5); padding-left: 12px; opacity: 0.85; }
.collab-editor .ProseMirror pre { background: rgba(127,127,127,0.15); border-radius: 6px; padding: 10px 12px; font-family: ui-monospace, monospace; white-space: pre-wrap; }
.collab-editor .ProseMirror code { font-family: ui-monospace, monospace; }
.collab-editor .ProseMirror table { border-collapse: collapse; margin: 8px 0; width: 100%; }
.collab-editor .ProseMirror td, .collab-editor .ProseMirror th { border: 1px solid rgba(127,127,127,0.45); padding: 4px 8px; vertical-align: top; min-width: 60px; }
.collab-editor .ProseMirror th { font-weight: 600; background: rgba(127,127,127,0.12); }
.collab-editor[data-readonly="true"] .ProseMirror { opacity: 0.6; }
.collab-toolbar button { display: inline-flex; align-items: center; justify-content: center; min-width: 32px; min-height: 32px; border: 1px solid transparent; border-radius: 6px; padding: 2px 6px; font-size: 13px; color: rgb(var(--color-foreground)); background: transparent; cursor: pointer; }
.collab-toolbar button[aria-pressed="true"] { background: rgba(var(--color-primary), 0.14); }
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

/** "Add link": asks the server what the link becomes and inserts it. */
function LinkForm({ editor, editable }: { editor: Editor; editable: boolean }) {
  const { t } = useTranslation();
  const api = useApi();
  const [open, setOpen] = useState(false);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const submit = async () => {
    if (url.trim() === "") return;
    setBusy(true);
    setFailed(false);
    try {
      const preview = await api.embeds.preview(url.trim());
      // After the selection, so a selected embed is never replaced.
      editor.chain().focus().insertContentAt(editor.state.selection.to, previewNode(preview)).run();
      setUrl("");
      setOpen(false);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  if (!open) {
    return (
      <button
        type="button"
        aria-label={t("editor.actions.link")}
        disabled={!editable}
        onClick={() => {
          setOpen(true);
        }}
      >
        <Icon icon="link" size={18} />
      </button>
    );
  }
  return (
    <form
      className="collab-link-form"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <input
        aria-label={t("editor.link.label")}
        placeholder="https://"
        value={url}
        autoFocus
        onChange={(event) => {
          setUrl(event.target.value);
        }}
      />
      <button type="submit" aria-label={t("editor.link.add")} disabled={busy || !editable}>
        <Icon icon="confirm" size={18} />
      </button>
      <button
        type="button"
        aria-label={t("editor.link.cancel")}
        onClick={() => {
          setOpen(false);
          setFailed(false);
        }}
      >
        <Icon icon="close" size={18} />
      </button>
      {failed ? <span role="alert">{t("editor.link.failed")}</span> : null}
    </form>
  );
}

type ActionKey =
  | "h1"
  | "h2"
  | "bold"
  | "italic"
  | "bulletList"
  | "orderedList"
  | "taskList"
  | "codeBlock"
  | "blockquote"
  | "table"
  | "addRow"
  | "addColumn"
  | "deleteTable";

type Action = {
  key: ActionKey;
  active?: (editor: Editor) => boolean;
  run: (editor: Editor) => void;
};

/** The Y4 formats: headings, lists, to-dos, code, quotes and tables. */
const ACTIONS: Action[] = [
  {
    key: "h1",
    active: (e) => e.isActive("heading", { level: 1 }),
    run: (e) => e.chain().focus().toggleHeading({ level: 1 }).run(),
  },
  {
    key: "h2",
    active: (e) => e.isActive("heading", { level: 2 }),
    run: (e) => e.chain().focus().toggleHeading({ level: 2 }).run(),
  },
  {
    key: "bold",
    active: (e) => e.isActive("bold"),
    run: (e) => e.chain().focus().toggleBold().run(),
  },
  {
    key: "italic",
    active: (e) => e.isActive("italic"),
    run: (e) => e.chain().focus().toggleItalic().run(),
  },
  {
    key: "bulletList",
    active: (e) => e.isActive("bulletList"),
    run: (e) => e.chain().focus().toggleBulletList().run(),
  },
  {
    key: "orderedList",
    active: (e) => e.isActive("orderedList"),
    run: (e) => e.chain().focus().toggleOrderedList().run(),
  },
  {
    key: "taskList",
    active: (e) => e.isActive("taskList"),
    run: (e) => e.chain().focus().toggleTaskList().run(),
  },
  {
    key: "codeBlock",
    active: (e) => e.isActive("codeBlock"),
    run: (e) => e.chain().focus().toggleCodeBlock().run(),
  },
  {
    key: "blockquote",
    active: (e) => e.isActive("blockquote"),
    run: (e) => e.chain().focus().toggleBlockquote().run(),
  },
  {
    key: "table",
    active: (e) => e.isActive("table"),
    run: (e) => e.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run(),
  },
  { key: "addRow", run: (e) => e.chain().focus().addRowAfter().run() },
  { key: "addColumn", run: (e) => e.chain().focus().addColumnAfter().run() },
  { key: "deleteTable", run: (e) => e.chain().focus().deleteTable().run() },
];

const TABLE_ONLY = new Set<ActionKey>(["addRow", "addColumn", "deleteTable"]);

/** UX1: each action is drawn from the shared icon dictionary; its name stays in aria-label. */
const ACTION_ICON: Record<ActionKey, IconMeaning> = {
  h1: "heading1",
  h2: "heading2",
  bold: "bold",
  italic: "italic",
  bulletList: "bulletList",
  orderedList: "orderedList",
  taskList: "taskList",
  codeBlock: "codeBlock",
  blockquote: "quote",
  table: "table",
  addRow: "addRow",
  addColumn: "addColumn",
  deleteTable: "deleteTable",
};

function Toolbar({ editor, editable }: { editor: Editor; editable: boolean }) {
  const { t } = useTranslation();
  const state = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      active: Object.fromEntries(ACTIONS.map((a) => [a.key, a.active?.(e) ?? false])),
      inTable: e.isActive("table"),
    }),
  });
  return (
    <div
      className="collab-toolbar"
      role="toolbar"
      aria-label={t("editor.toolbar")}
      style={{ display: "flex", flexWrap: "wrap", gap: 6 }}
    >
      {ACTIONS.filter((a) => !TABLE_ONLY.has(a.key) || state.inTable).map((action) => (
        <button
          key={action.key}
          type="button"
          aria-label={t(`editor.actions.${action.key}`)}
          aria-pressed={action.active === undefined ? undefined : state.active[action.key]}
          disabled={!editable}
          onMouseDown={(event) => {
            // Keep the selection in the editor.
            event.preventDefault();
          }}
          onClick={() => {
            action.run(editor);
          }}
        >
          <Icon icon={ACTION_ICON[action.key]} size={18} />
        </button>
      ))}
      <LinkForm editor={editor} editable={editable} />
    </div>
  );
}

/**
 * Web editor (ADR-0019): TipTap on the DOM, synchronised with Yjs over y-websocket. The browser
 * sends the session cookie on the handshake by itself (the server checks the Origin). Online
 * only (ADR-0003): while the connection is down the editor is read-only; y-websocket reconnects
 * and resynchronises, so anything typed before the drop is sent once it is back.
 */
export function CollabEditor({ pageId, user, readOnly = false }: CollabEditorProps) {
  const { t } = useTranslation();
  const doc = useMemo(() => new Y.Doc(), []);
  const provider = useMemo(
    () => new WebsocketProvider(collabServerUrl(), pageId, doc),
    [doc, pageId],
  );
  const [status, setStatus] = useState<CollabStatus>("connecting");
  const [synced, setSynced] = useState(false);
  const [present, setPresent] = useState<Presence[]>([]);

  useEffect(() => {
    const onStatus = ({ status: next }: { status: CollabStatus }) => {
      setStatus(next);
    };
    const onSync = (isSynced: boolean) => {
      setSynced(isSynced);
    };
    // A dead network can leave the socket looking open for a while; go read-only at once and
    // resynchronise when the browser is back online.
    const onOffline = () => {
      provider.disconnect();
    };
    const onOnline = () => {
      provider.connect();
    };
    // Y3: who else has the page open; someone who leaves drops out with their cursor.
    const onAwareness = () => {
      setPresent(presentPeople(provider.awareness.getStates(), doc.clientID, user.id));
    };
    provider.on("status", onStatus);
    provider.on("sync", onSync);
    provider.awareness.on("change", onAwareness);
    window.addEventListener("offline", onOffline);
    window.addEventListener("online", onOnline);
    return () => {
      window.removeEventListener("offline", onOffline);
      window.removeEventListener("online", onOnline);
      provider.off("status", onStatus);
      provider.off("sync", onSync);
      provider.awareness.off("change", onAwareness);
      provider.destroy();
      doc.destroy();
    };
  }, [doc, provider, user.id]);

  const editable = !readOnly && status === "connected" && synced;
  const editor = useEditor({
    editable: false,
    extensions: [
      ...pageExtensions(),
      Collaboration.configure({ document: doc, field: PAGE_FIELD }),
      CollaborationCaret.configure({
        provider,
        user: { id: user.id, name: user.name, color: cursorColor(user.id) },
      }),
    ],
  });

  useEffect(() => {
    editor.setEditable(editable);
  }, [editor, editable]);

  const label =
    status === "connected" && synced
      ? readOnly
        ? t("editor.status.viewOnly")
        : t("editor.status.connected")
      : status === "disconnected"
        ? t("editor.status.disconnected")
        : t("editor.status.connecting");

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 8, flex: 1 }}>
      <style>{EDITOR_CSS}</style>
      <span
        data-testid="collab-status"
        data-status={editable ? "editable" : "readonly"}
        role="status"
        style={{ fontSize: 12, opacity: 0.7, color: "rgb(var(--color-foreground))" }}
      >
        {label}
      </span>
      {present.length > 0 ? (
        <div
          data-testid="collab-presence"
          aria-label={t("editor.presence.label")}
          style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center", fontSize: 12 }}
        >
          <span style={{ opacity: 0.7, color: "rgb(var(--color-foreground))" }}>
            {t("editor.presence.label")}
          </span>
          {present.map((person) => (
            <span key={person.id} style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
              <span
                aria-hidden
                style={{ width: 8, height: 8, borderRadius: 4, background: person.color }}
              />
              <span style={{ color: "rgb(var(--color-foreground))" }}>
                {person.self ? t("editor.presence.youElsewhere") : person.name}
              </span>
            </span>
          ))}
        </div>
      ) : null}
      {readOnly ? null : <Toolbar editor={editor} editable={editable} />}
      <div
        data-testid="collab-editor"
        data-readonly={editable ? "false" : "true"}
        className="collab-editor"
        style={{
          border: "1px solid rgba(127,127,127,0.4)",
          borderRadius: 8,
          padding: 12,
          minHeight: 260,
        }}
      >
        <EditorContent editor={editor} />
      </div>
    </div>
  );
}
