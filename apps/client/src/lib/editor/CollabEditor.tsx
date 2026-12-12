import {
  BridgeExtension,
  ColorBridge,
  DEFAULT_TOOLBAR_ITEMS,
  type EditorBridge,
  HighlightBridge,
  HistoryBridge,
  ImageBridge,
  RichText,
  TenTapStartKit,
  Toolbar,
  useBridgeState,
  useEditorBridge,
} from "@10play/tentap-editor";
import { Text, themes, useScheme } from "@secondbrain/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { credentials } from "@/lib/api";

import { type CollabEditorProps, type CollabStatus, collabServerUrl, cursorColor } from "./collab";
import { fromBase64, toBase64 } from "./native/base64";
import { editorHtml } from "./native/editorHtml";
import { slashLabels } from "./slashLabels";
import { isToNative, type StartOptions, type ToNative, type ToWeb } from "./native/protocol";

/** The real socket for one editor; the WebView only sees relayed frames. */
interface Relay {
  url: string;
  token: string | null;
  /** The WebView's current connection id and its socket (see `native/protocol.ts`). */
  id: string | null;
  socket: WebSocket | null;
  toWeb: ((message: ToWeb) => void) | null;
}

type CollabMembers = { collabStart: (options: StartOptions) => void };

/**
 * The bridges of the WebView bundle (`editor-web/main.tsx`), which must match it: the web
 * editor's nodes and marks, without history (Yjs keeps it) or image, colour and highlight.
 */
const LEFT_OUT: readonly unknown[] = [HistoryBridge, ImageBridge, ColorBridge, HighlightBridge];
const PAGE_BRIDGES = TenTapStartKit.filter((bridge) => !LEFT_OUT.includes(bridge));

/** Undo and redo need TenTap's history bridge, which Yjs replaces. */
const TOOLBAR_ITEMS = DEFAULT_TOOLBAR_ITEMS.filter(
  (item) => item.label !== "Undo" && item.label !== "Redo",
);

/**
 * Native page editor (ADR-0019, T4.2.2): 10tap-editor (TipTap in a WebView) with a custom bundle
 * that adds TipTap Collaboration and the web editor's schema. React Native opens
 * `/collab/{page_id}` with the bearer token and relays binary frames to and from the WebView's
 * y-websocket, so the token never enters the WebView.
 */
export function CollabEditor({ pageId, user, readOnly = false }: CollabEditorProps) {
  const { t } = useTranslation();
  const scheme = useScheme();
  const relay = useRef<Relay>({ url: "", token: null, id: null, socket: null, toWeb: null });
  relay.current.url = `${collabServerUrl()}/${pageId}`;
  relay.current.token = credentials.token;
  const [status, setStatus] = useState<CollabStatus>("connecting");
  const [synced, setSynced] = useState(false);
  const [schemaMismatch, setSchemaMismatch] = useState(false);

  const bridge = useMemo(
    () =>
      new BridgeExtension<object, CollabMembers, ToWeb | ToNative>({
        forceName: "collabRelay",
        extendEditorInstance: (sendBridgeMessage) => {
          relay.current.toWeb = sendBridgeMessage;
          return {
            collabStart: (options) => sendBridgeMessage({ type: "collab-start", payload: options }),
          };
        },
        onEditorMessage: (message) => {
          if (!isToNative(message)) return false;
          const r = relay.current;
          switch (message.type) {
            case "collab-connect": {
              const { id } = message.payload;
              r.socket?.close();
              // React Native's WebSocket accepts headers as a third argument.
              const NativeSocket = WebSocket as unknown as new (
                url: string,
                protocols: string[] | null,
                options: { headers: Record<string, string> },
              ) => WebSocket;
              const socket = new NativeSocket(r.url, null, {
                headers: r.token === null ? {} : { Authorization: `Bearer ${r.token}` },
              });
              socket.binaryType = "arraybuffer";
              socket.onopen = () => {
                setStatus("connected");
                r.toWeb?.({ type: "collab-open", payload: { id } });
              };
              socket.onmessage = (event: MessageEvent<ArrayBuffer>) => {
                r.toWeb?.({
                  type: "collab-recv",
                  payload: { id, data: toBase64(new Uint8Array(event.data)) },
                });
              };
              socket.onclose = () => {
                if (r.socket === socket) {
                  r.socket = null;
                  setStatus("disconnected");
                }
                r.toWeb?.({ type: "collab-closed", payload: { id } });
              };
              r.id = id;
              r.socket = socket;
              return true;
            }
            case "collab-send":
              if (message.payload.id === r.id) r.socket?.send(fromBase64(message.payload.data));
              return true;
            case "collab-disconnect":
              if (message.payload.id === r.id) {
                r.socket?.close();
                r.socket = null;
                r.id = null;
              }
              return true;
            case "collab-state":
              setSynced(message.payload.synced);
              return true;
            case "collab-schema-mismatch":
              setSchemaMismatch(true);
              return true;
            default:
              return false;
          }
        },
      }),
    [],
  );

  const editor = useEditorBridge({
    customSource: editorHtml,
    avoidIosKeyboard: true,
    bridgeExtensions: [...PAGE_BRIDGES, bridge],
  }) as EditorBridge & CollabMembers;
  const { isReady } = useBridgeState(editor);

  const colors = themes[scheme];
  useEffect(() => {
    if (!isReady) return;
    editor.collabStart({
      user: { id: user.id, name: user.name, color: cursorColor(user.id) },
      readOnly,
      theme: {
        foreground: colors.foreground,
        background: colors.background,
        muted: colors.muted,
        border: colors.border,
        primary: colors.primary,
        surface: colors.surface,
        surfaceHover: colors["surface-2"],
        selected: colors["primary-soft"],
      },
      slash: slashLabels(t),
    });
  }, [editor, isReady, user.id, user.name, readOnly, colors, t]);

  useEffect(
    () => () => {
      relay.current.socket?.close();
      relay.current.socket = null;
    },
    [],
  );

  const label = schemaMismatch
    ? t("editor.status.schemaMismatch")
    : status === "connected" && synced
      ? readOnly
        ? t("editor.status.viewOnly")
        : t("editor.status.connected")
      : status === "disconnected"
        ? t("editor.status.disconnected")
        : t("editor.status.connecting");

  return (
    <View className="flex-1 gap-2">
      <Text
        tone={schemaMismatch ? "danger" : "muted"}
        testID="collab-status"
        accessibilityLiveRegion="polite"
      >
        {label}
      </Text>
      {/* Above the page, not floating over the keyboard: the page screen scrolls, so a
          toolbar at the bottom ends up under the keyboard (T4.2.2). */}
      {readOnly || schemaMismatch ? null : (
        <View style={{ height: 44 }}>
          <Toolbar editor={editor} items={TOOLBAR_ITEMS} hidden={false} />
        </View>
      )}
      <View className="flex-1 overflow-hidden rounded-md border border-border">
        <RichText editor={editor} />
      </View>
    </View>
  );
}
