import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import { useApi } from "@secondbrain/api-client/react";
import { fontFor, Icon, type IconMeaning } from "@secondbrain/ui";
import { type Editor, EditorContent, useEditor, useEditorState } from "@tiptap/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { WebsocketProvider } from "y-websocket";
import * as Y from "yjs";

import {
  type CollabEditorProps,
  type CollabStatus,
  collabServerUrl,
  cursorColor,
  PAGE_FIELD,
  presentPeople,
} from "./collab";
import { EDITOR_CSS } from "./editorCss";
import { previewNode } from "./embeds";
import { NoNestedTables } from "./tables";
import { pageExtensions } from "./schema";
import { slashLabels } from "./slashLabels";
import { SLASH_CSS, SlashMenu } from "./slashMenu";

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
  | "deleteRow"
  | "deleteColumn"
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
  { key: "deleteRow", run: (e) => e.chain().focus().deleteRow().run() },
  { key: "deleteColumn", run: (e) => e.chain().focus().deleteColumn().run() },
  { key: "deleteTable", run: (e) => e.chain().focus().deleteTable().run() },
];

const TABLE_ONLY = new Set<ActionKey>([
  "addRow",
  "addColumn",
  "deleteRow",
  "deleteColumn",
  "deleteTable",
]);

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
  deleteRow: "deleteRow",
  deleteColumn: "deleteColumn",
  deleteTable: "deleteTable",
};

/** The app's faces for the page text (design: Defter): Newsreader, headings in the display face. */
const FACES = {
  "--editor-font": fontFor("editor", 400),
  "--editor-font-strong": fontFor("editor", 600),
  "--editor-heading": fontFor("display", 600),
  "--slash-font": fontFor("body", 400),
} as React.CSSProperties;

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
    <div className="collab-toolbar" role="toolbar" aria-label={t("editor.toolbar")}>
      {ACTIONS.filter((a) => !TABLE_ONLY.has(a.key) || state.inTable).map((action) => (
        <button
          key={action.key}
          type="button"
          aria-label={t(`editor.actions.${action.key}`)}
          aria-pressed={action.active === undefined ? undefined : state.active[action.key]}
          // Y4: no table inside a table.
          disabled={!editable || (action.key === "table" && state.inTable)}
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
export function CollabEditor({
  pageId,
  user,
  readOnly = false,
  onPresence,
  onLinkItem,
}: CollabEditorProps) {
  const { t } = useTranslation();
  const doc = useMemo(() => new Y.Doc(), []);
  const provider = useMemo(
    () => new WebsocketProvider(collabServerUrl(), pageId, doc),
    [doc, pageId],
  );
  const [status, setStatus] = useState<CollabStatus>("connecting");
  const [synced, setSynced] = useState(false);
  // The latest callback, so a new one from the parent does not reconnect the socket.
  const reportPresence = useRef(onPresence);
  useEffect(() => {
    reportPresence.current = onPresence;
  }, [onPresence]);

  // The "/" menu reads these when it is drawn, so a new language or right needs no new editor.
  const slash = useRef({ labels: slashLabels(t), linkItem: onLinkItem });
  useEffect(() => {
    slash.current = { labels: slashLabels(t), linkItem: onLinkItem };
  }, [t, onLinkItem]);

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
      reportPresence.current?.(
        presentPeople(provider.awareness.getStates(), doc.clientID, user.id),
      );
    };
    provider.on("status", onStatus);
    provider.on("sync", onSync);
    provider.awareness.on("change", onAwareness);
    // The socket opens while rendering, so people already on the page may have arrived before
    // this effect subscribed: read the states once now.
    onAwareness();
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
      reportPresence.current?.([]);
    };
  }, [doc, provider, user.id]);

  const editable = !readOnly && status === "connected" && synced;
  const editor = useEditor({
    editable: false,
    extensions: [
      ...pageExtensions(),
      NoNestedTables,
      SlashMenu.configure({
        labels: () => slash.current.labels,
        linkItem: () => slash.current.linkItem ?? null,
      }),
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
    <div className="collab-root" style={FACES}>
      <style>{EDITOR_CSS + SLASH_CSS}</style>
      <div className="collab-head">
        {readOnly ? null : <Toolbar editor={editor} editable={editable} />}
        <span
          data-testid="collab-status"
          data-status={editable ? "editable" : "readonly"}
          role="status"
          className="collab-status"
        >
          {status === "connected" && synced && !readOnly ? (
            <Icon icon="confirm" size={14} tone="primary" strokeWidth={2.6} />
          ) : null}
          {label}
        </span>
      </div>
      <div
        data-testid="collab-editor"
        data-readonly={editable ? "false" : "true"}
        className="collab-editor"
      >
        <EditorContent editor={editor} />
      </div>
      {readOnly ? null : <p className="collab-hint">{t("editor.slash.hint")}</p>}
    </div>
  );
}
