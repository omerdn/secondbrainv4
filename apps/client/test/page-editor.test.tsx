import { getSchema } from "@tiptap/react";
import { act, render, screen } from "@testing-library/react-native";
import { Text, View } from "react-native";

import { CollabEditor } from "@/lib/editor/CollabEditor";
import type { StartOptions, ToNative, ToWeb } from "@/lib/editor/native/protocol";
import { pageExtensions, SERVER_LINE_ATTRIBUTES, schemaFingerprint } from "@/lib/editor/schema";
import { i18n } from "@/lib/i18n";

/** A stand-in for 10tap-editor: records the bridges and the WebView's side of the relay. */
const mockFake: {
  bridges: { name?: string }[];
  relay: {
    onEditorMessage: (message: ToNative) => boolean;
    extendEditorInstance: (send: (message: ToWeb) => void) => object;
  } | null;
  toWeb: ToWeb[];
  started: StartOptions[];
  toolbar: string[] | null;
} = { bridges: [], relay: null, toWeb: [], started: [], toolbar: null };

jest.mock("@10play/tentap-editor", () => {
  const bridge = (name: string) => ({ name });
  return {
    BridgeExtension: class {
      name: string;
      constructor(config: { forceName: string }) {
        this.name = config.forceName;
        mockFake.relay = config as never;
      }
    },
    ...(() => {
      const kit = ["core", "bold", "taskList", "history", "image", "color", "highlight"].map(
        bridge,
      );
      return {
        TenTapStartKit: kit,
        HistoryBridge: kit[3],
        ImageBridge: kit[4],
        ColorBridge: kit[5],
        HighlightBridge: kit[6],
      };
    })(),
    DEFAULT_TOOLBAR_ITEMS: [{ label: "Bold" }, { label: "Undo" }, { label: "Redo" }],
    useEditorBridge: (options: { bridgeExtensions: { name?: string }[] }) => {
      mockFake.bridges = options.bridgeExtensions;
      const members = mockFake.relay?.extendEditorInstance((message) => {
        mockFake.toWeb.push(message);
        if (message.type === "collab-start") mockFake.started.push(message.payload);
      });
      return { ...members };
    },
    useBridgeState: () => ({ isReady: true }),
    RichText: () => null,
    Toolbar: ({ items }: { items: { label: string }[] }) => {
      mockFake.toolbar = items.map((item) => item.label);
      return null;
    },
  };
});
jest.mock("@/lib/editor/native/editorHtml", () => ({ editorHtml: "<html></html>" }));

/** Sockets the relay opened, with the headers they were opened with. */
const sockets: FakeSocket[] = [];
class FakeSocket {
  binaryType = "blob";
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: ArrayBuffer }) => void) | null = null;
  onclose: (() => void) | null = null;
  sent: Uint8Array[] = [];
  closed = false;
  constructor(
    readonly url: string,
    _protocols: unknown,
    readonly options: { headers: Record<string, string> },
  ) {
    sockets.push(this);
  }
  send(data: Uint8Array) {
    this.sent.push(data);
  }
  close() {
    this.closed = true;
  }
}

const user = { id: "u1", name: "Ada" };

beforeAll(() => i18n.changeLanguage("tr"));
beforeEach(() => {
  mockFake.bridges = [];
  mockFake.relay = null;
  mockFake.toWeb = [];
  mockFake.started = [];
  mockFake.toolbar = null;
  sockets.length = 0;
  (globalThis as { WebSocket: unknown }).WebSocket = FakeSocket;
});

async function fromWeb(message: ToNative) {
  await act(() => {
    mockFake.relay?.onEditorMessage(message);
    return Promise.resolve();
  });
}

describe("page schema (T4.2.2)", () => {
  it("has the web editor's blocks, so the mobile editor must know them too", () => {
    const fingerprint = schemaFingerprint(getSchema(pageExtensions()));
    for (const node of ["table", "tableCell", "taskItem", "codeBlock", "embed", "linkPreview"]) {
      expect(fingerprint.some((line) => line.startsWith(`node ${node}(`))).toBe(true);
    }
    // Process page lines keep their link to the entry (T3).
    const paragraph = fingerprint.find((line) => line.startsWith("node paragraph("));
    for (const name of SERVER_LINE_ATTRIBUTES) expect(paragraph).toContain(name);
    // Marks that only TenTap has are not part of the page.
    expect(fingerprint.some((line) => /^mark (textStyle|highlight)\(/u.test(line))).toBe(false);
    expect(fingerprint.some((line) => line.startsWith("node image("))).toBe(false);
  });

  it("is sorted and stable", () => {
    const a = schemaFingerprint(getSchema(pageExtensions()));
    const b = schemaFingerprint(getSchema(pageExtensions()));
    expect(a).toEqual(b);
    expect([...a].sort()).toEqual(a);
  });
});

describe("native page editor (T4.2.2)", () => {
  it("starts the WebView with the user, write access and the theme, without undo/redo", async () => {
    await render(<CollabEditor pageId="p1" user={user} />);
    expect(mockFake.started).toHaveLength(1);
    expect(mockFake.started[0]).toMatchObject({ user: { id: "u1", name: "Ada" }, readOnly: false });
    expect(mockFake.started[0]?.theme.foreground).toMatch(/^#/u);
    expect(mockFake.toolbar).toEqual(["Bold"]);
    // No history, image, colour or highlight bridge: Yjs keeps history, the web lacks the rest.
    const names = mockFake.bridges.map((b) => b.name);
    expect(names).toEqual(["core", "bold", "taskList", "collabRelay"]);
  });

  it("relays frames over an authenticated socket and edits only after the first sync", async () => {
    await render(<CollabEditor pageId="p1" user={user} />);
    expect(screen.getByText(i18n.t("editor.status.connecting"))).toBeTruthy();
    await fromWeb({ type: "collab-connect", payload: { id: "c1" } });
    const socket = sockets[0];
    expect(socket?.url).toMatch(/\/collab\/p1$/u);
    expect(socket?.binaryType).toBe("arraybuffer");
    await act(() => {
      socket?.onopen?.();
      return Promise.resolve();
    });
    expect(mockFake.toWeb).toContainEqual({ type: "collab-open", payload: { id: "c1" } });
    // Connected but not synced yet: still "connecting".
    expect(screen.getByText(i18n.t("editor.status.connecting"))).toBeTruthy();
    await fromWeb({ type: "collab-state", payload: { synced: true, editable: true } });
    expect(screen.getByText(i18n.t("editor.status.connected"))).toBeTruthy();

    await fromWeb({ type: "collab-send", payload: { id: "c1", data: "AQI=" } });
    expect(Array.from(socket?.sent[0] ?? [])).toEqual([1, 2]);
    // A stale connection id is ignored.
    await fromWeb({ type: "collab-send", payload: { id: "old", data: "AQI=" } });
    expect(socket?.sent).toHaveLength(1);

    await act(() => {
      socket?.onmessage?.({ data: new Uint8Array([3]).buffer });
      return Promise.resolve();
    });
    expect(mockFake.toWeb).toContainEqual({
      type: "collab-recv",
      payload: { id: "c1", data: "Aw==" },
    });

    await act(() => {
      socket?.onclose?.();
      return Promise.resolve();
    });
    expect(screen.getByText(i18n.t("editor.status.disconnected"))).toBeTruthy();
  });

  it("stays read-only and says so when the WebView's schema differs", async () => {
    await render(<CollabEditor pageId="p1" user={user} />);
    // The toolbar mock records each render; nothing renders it after the mismatch.
    mockFake.toolbar = null;
    await fromWeb({ type: "collab-schema-mismatch", payload: {} });
    expect(screen.getByText(i18n.t("editor.status.schemaMismatch"))).toBeTruthy();
    expect(mockFake.toolbar).toBeNull();
  });

  it("passes read-only pages through and hides the toolbar", async () => {
    await render(
      <View>
        <CollabEditor pageId="p1" user={user} readOnly />
        <Text>page</Text>
      </View>,
    );
    expect(mockFake.started[0]?.readOnly).toBe(true);
    expect(mockFake.toolbar).toBeNull();
  });
});
