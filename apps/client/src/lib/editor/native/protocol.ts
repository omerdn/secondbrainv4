/**
 * Messages between the native side and the editor WebView for collaborative editing
 * (spike T0.6.2, ADR-0019).
 *
 * The WebView cannot authenticate a WebSocket itself (no session cookie, no Authorization
 * header, `null` Origin), and the session token must not enter it. So y-websocket inside the
 * WebView talks to a stand-in socket that relays frames over the 10tap bridge, and React
 * Native opens the real `/collab/{page_id}` socket with the bearer token.
 *
 * Every relayed connection has an id chosen by the WebView. Messages for any other id are
 * stale (the WebView reconnected, or its page was replaced) and are ignored on both sides;
 * otherwise the old socket's close would tear down the new connection.
 */
import type { SlashLabels } from "../slashMenu";

/** What the WebView needs to start: who edits, whether they may, and the app's colours. */
export interface StartOptions {
  /** Shown to others as the live cursor's label and colour (the web editor reads `id` too). */
  user: { id: string; name: string; color: string };
  readOnly: boolean;
  theme: {
    foreground: string;
    background: string;
    muted: string;
    border: string;
    primary: string;
    /** The "/" menu's surface, its pressed row and its chosen row. */
    surface: string;
    surfaceHover: string;
    selected: string;
  };
  /** The "/" menu's texts in the app's language. */
  slash: SlashLabels;
}

export type ToWeb =
  /** Start collaborating. */
  | { type: "collab-start"; payload: StartOptions }
  | { type: "collab-open"; payload: { id: string } }
  /** A binary y-sync frame from the server, base64. */
  | { type: "collab-recv"; payload: { id: string; data: string } }
  | { type: "collab-closed"; payload: { id: string } };

export type ToNative =
  /** The WebView's provider wants connection `id` (replacing any previous one). */
  | { type: "collab-connect"; payload: { id: string } }
  /** A binary y-sync frame for the server, base64. */
  | { type: "collab-send"; payload: { id: string; data: string } }
  | { type: "collab-disconnect"; payload: { id: string } }
  /** Whether the first sync is done and the page can be edited now. */
  | { type: "collab-state"; payload: { synced: boolean; editable: boolean } }
  /** The WebView's schema differs from the web editor's; it stays read-only (see `schema.ts`). */
  | { type: "collab-schema-mismatch"; payload: Record<string, never> };

const TO_NATIVE = new Set<string>([
  "collab-connect",
  "collab-send",
  "collab-disconnect",
  "collab-state",
  "collab-schema-mismatch",
]);

export function isToNative(message: { type: string }): message is ToNative {
  return TO_NATIVE.has(message.type);
}
