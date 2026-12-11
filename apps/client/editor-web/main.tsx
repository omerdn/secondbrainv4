/**
 * The editor page loaded into the native WebView (10tap advanced setup, ADR-0019, T4.2.2):
 * TenTap bridges + TipTap Collaboration on the page's Yjs document. y-websocket's socket is a
 * relay over the bridge; React Native holds the real authenticated connection.
 *
 * The schema is the web editor's (`src/lib/editor/schema.ts`): TenTap's bridges bring the basic
 * nodes and marks, the shared module the rest. On start the editor compares its schema with the
 * web one and stays read-only on any difference, so it never drops content it does not know.
 *
 * Built with `pnpm editor:build` into `src/lib/editor/native/editorHtml.js`.
 */
import {
  BridgeExtension,
  ColorBridge,
  HighlightBridge,
  HistoryBridge,
  ImageBridge,
  TenTapStartKit,
  useTenTap,
} from "@10play/tentap-editor/web";
import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import { TableKit } from "@tiptap/extension-table";
import { type Editor as TipTapEditor, EditorContent, getSchema } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { useEffect } from "react";
import { createRoot } from "react-dom/client";
import { WebsocketProvider } from "y-websocket";
import * as Y from "yjs";

import { fromBase64, toBase64 } from "../src/lib/editor/native/base64";
import type { StartOptions, ToNative, ToWeb } from "../src/lib/editor/native/protocol";
import {
  EmbedNode,
  LinkPreviewNode,
  PAGE_FIELD,
  pageExtensions,
  schemaFingerprint,
  ServerLineAttributes,
} from "../src/lib/editor/schema";

import { SLASH_CSS, SlashMenu } from "../src/lib/editor/slashMenu";

type Post = (message: ToNative) => void;
let post: Post | null = null;

/** Minimal WebSocket stand-in for y-websocket; frames travel over the bridge. */
class RelaySocket {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSING = 2;
  static readonly CLOSED = 3;
  static current: RelaySocket | null = null;

  readonly CONNECTING = 0;
  readonly OPEN = 1;
  readonly CLOSING = 2;
  readonly CLOSED = 3;
  /** Distinguishes this connection from earlier ones (see `protocol.ts`). */
  readonly id = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
  binaryType = "arraybuffer";
  readyState = RelaySocket.CONNECTING;
  onopen: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: ArrayBuffer }) => void) | null = null;
  onclose: ((event: unknown) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;

  constructor() {
    RelaySocket.current = this;
    post?.({ type: "collab-connect", payload: { id: this.id } });
  }

  send(data: ArrayBuffer | Uint8Array) {
    const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
    post?.({ type: "collab-send", payload: { id: this.id, data: toBase64(bytes) } });
  }

  close() {
    if (this.readyState === RelaySocket.CLOSED) return;
    this.readyState = RelaySocket.CLOSED;
    post?.({ type: "collab-disconnect", payload: { id: this.id } });
    this.onclose?.({});
  }
}

const doc = new Y.Doc();
// The URL and room are placeholders: native knows the real page and opens the socket.
const provider = new WebsocketProvider("ws://relay", "page", doc, {
  connect: false,
  WebSocketPolyfill: RelaySocket as unknown as typeof WebSocket,
});

/** Set by `collab-start`; editing waits for it, the first sync and a matching schema. */
let options: StartOptions | null = null;
let schemaMatches = false;
let editorRef: TipTapEditor | null = null;

function updateEditable() {
  const editable = options !== null && !options.readOnly && schemaMatches && provider.synced;
  if (editorRef !== null && editorRef.isEditable !== editable) editorRef.setEditable(editable);
  post?.({ type: "collab-state", payload: { synced: provider.synced, editable } });
}

provider.on("sync", updateEditable);

/** Colours of the app's theme, so the page matches light and dark mode. */
function applyTheme(theme: StartOptions["theme"]) {
  const root = document.documentElement.style;
  root.setProperty("--fg", theme.foreground);
  root.setProperty("--bg", theme.background);
  root.setProperty("--muted", theme.muted);
  root.setProperty("--border", theme.border);
  root.setProperty("--accent", theme.primary);
  root.setProperty("--slash-bg", theme.surface);
  root.setProperty("--slash-ink", theme.foreground);
  root.setProperty("--slash-muted", theme.muted);
  root.setProperty("--slash-subtle", theme.muted);
  root.setProperty("--slash-border", theme.border);
  root.setProperty("--slash-hover", theme.surfaceHover);
  root.setProperty("--slash-selected", theme.selected);
}

const CollabRelayBridge = new BridgeExtension<object, object, ToWeb | ToNative>({
  forceName: "collabRelay",
  onBridgeMessage: (_editor, message, sendMessageBack) => {
    post = sendMessageBack;
    const socket = RelaySocket.current;
    switch (message.type) {
      case "collab-start": {
        options = message.payload;
        applyTheme(message.payload.theme);
        if (editorRef !== null && !schemaMatches) {
          post({ type: "collab-schema-mismatch", payload: {} });
        }
        provider.awareness.setLocalStateField("user", message.payload.user);
        provider.connect();
        updateEditable();
        return true;
      }
      case "collab-open":
        if (socket?.id === message.payload.id && socket.readyState === RelaySocket.CONNECTING) {
          socket.readyState = RelaySocket.OPEN;
          socket.onopen?.({});
        }
        return true;
      case "collab-recv":
        if (socket?.id === message.payload.id) {
          socket.onmessage?.({ data: fromBase64(message.payload.data).buffer as ArrayBuffer });
        }
        return true;
      case "collab-closed":
        if (socket?.id === message.payload.id && socket.readyState !== RelaySocket.CLOSED) {
          socket.readyState = RelaySocket.CLOSED;
          socket.onclose?.({});
        }
        return true;
      default:
        return false;
    }
  },
});

/**
 * TenTap's bridges for the nodes and marks the web editor has too. Left out: history (Yjs keeps
 * it) and image, colour and highlight, which the web editor does not know.
 */
const LEFT_OUT: readonly unknown[] = [HistoryBridge, ImageBridge, ColorBridge, HighlightBridge];
const PAGE_BRIDGES = TenTapStartKit.filter((bridge) => !LEFT_OUT.includes(bridge));

/** The web editor's StarterKit parts that no bridge brings. */
const RestOfStarterKit = StarterKit.configure({
  blockquote: false,
  bold: false,
  bulletList: false,
  code: false,
  document: false,
  dropcursor: false,
  hardBreak: false,
  heading: false,
  italic: false,
  link: false,
  listItem: false,
  orderedList: false,
  paragraph: false,
  strike: false,
  text: false,
  underline: false,
  undoRedo: false,
});

/** The web editor's schema, to compare with this editor's. */
const webSchema = schemaFingerprint(getSchema(pageExtensions()));

function Editor() {
  const editor = useTenTap({
    bridges: [...PAGE_BRIDGES, CollabRelayBridge],
    tiptapOptions: {
      editable: false,
      extensions: [
        RestOfStarterKit,
        TableKit.configure({ table: { resizable: false } }),
        ServerLineAttributes,
        EmbedNode,
        LinkPreviewNode,
        // Linking the page to an item stays in the page's top bar on mobile.
        SlashMenu.configure({ labels: () => options?.slash ?? null }),
        Collaboration.configure({ document: doc, field: PAGE_FIELD }),
        CollaborationCaret.configure({ provider, user: { name: "…", color: "#2563eb" } }),
      ],
    },
  });
  useEffect(() => {
    if (editor === null) return;
    editorRef = editor;
    const own = schemaFingerprint(editor.schema);
    schemaMatches =
      own.length === webSchema.length && own.every((line, i) => line === webSchema[i]);
    if (!schemaMatches) {
      console.error("page schema differs from the web editor", { own, web: webSchema });
      post?.({ type: "collab-schema-mismatch", payload: {} });
    }
    updateEditable();
  }, [editor]);
  return <EditorContent editor={editor} />;
}

const PAGE_CSS = `
html { --slash-font: -apple-system, system-ui, sans-serif; --slash-shadow: 0 12px 32px rgba(30,27,23,.14), 0 0 0 1px rgba(30,27,23,.06); }
html, body { background: var(--bg, #fff); color: var(--fg, #111827); }
.ProseMirror { outline: none; min-height: 240px; padding: 8px 12px; color: var(--fg, #111827); caret-color: var(--accent, #4f46e5); }
.ProseMirror[contenteditable="false"] { opacity: 0.7; }
.ProseMirror a { color: var(--accent, #4f46e5); }
.ProseMirror blockquote { border-left: 3px solid var(--border, #d1d5db); padding-left: 12px; opacity: 0.85; margin-left: 0; }
.ProseMirror pre { background: rgba(127,127,127,0.15); border-radius: 6px; padding: 10px 12px; white-space: pre-wrap; font-family: ui-monospace, monospace; }
.ProseMirror ul[data-type="taskList"] { list-style: none; padding-left: 0.2em; }
.ProseMirror ul[data-type="taskList"] li { display: flex; gap: 8px; align-items: flex-start; }
.ProseMirror ul[data-type="taskList"] li > div { flex: 1; }
.ProseMirror table { border-collapse: collapse; margin: 8px 0; width: 100%; }
.ProseMirror td, .ProseMirror th { border: 1px solid var(--border, #d1d5db); padding: 4px 8px; vertical-align: top; min-width: 48px; }
.ProseMirror th { font-weight: 600; background: rgba(127,127,127,0.12); }
.ProseMirror .page-embed iframe { width: 100%; min-height: 180px; aspect-ratio: 16 / 9; border: 0; border-radius: 8px; }
.ProseMirror .page-embed[data-embed="spotify"] iframe, .ProseMirror .page-embed[data-embed="soundcloud"] iframe { aspect-ratio: auto; height: 160px; min-height: 0; }
.ProseMirror .page-link-card { display: flex; gap: 12px; margin: 8px 0; padding: 10px 12px; border: 1px solid var(--border, #d1d5db); border-radius: 8px; text-decoration: none; color: inherit; }
.ProseMirror .page-link-card img { width: 80px; height: 56px; object-fit: cover; border-radius: 6px; }
.ProseMirror .page-link-card span { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.ProseMirror .page-link-card small { color: var(--muted, #6b7280); }
.collaboration-carets__caret { position: relative; margin: 0 -1px; border-left: 1px solid; border-right: 1px solid; pointer-events: none; }
.collaboration-carets__label { position: absolute; top: -1.4em; left: -1px; padding: 0 4px; border-radius: 3px 3px 3px 0; font: 600 11px -apple-system, sans-serif; white-space: nowrap; color: #fff; pointer-events: none; }
`;
const style = document.createElement("style");
style.textContent = PAGE_CSS + SLASH_CSS;
document.head.appendChild(style);

const root = document.getElementById("root");
if (root !== null) createRoot(root).render(<Editor />);
