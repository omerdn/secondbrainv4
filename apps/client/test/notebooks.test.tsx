import type { Item, Notebook, NotebookPage, NotebookSummary } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor, within } from "expo-router/testing-library";
import type * as RN from "react-native";
import { useWindowDimensions } from "react-native";

import { TITLE_MAX_CHARS, titleError } from "@/features/notebooks/model";
import { parseLastOpened } from "@/features/notebooks/NotebookWorkspace";
import { moveTargets } from "@/features/notebooks/MovePage";
import { pagePeople } from "@/features/notebooks/PagePeople";
import { i18n } from "@/lib/i18n";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

// The WebView editor has its own tests (`page-editor.test.tsx`).
jest.mock("@/lib/editor/CollabEditor", () => {
  const { Text: MockText } = jest.requireActual<typeof RN>("react-native");
  return {
    CollabEditor: ({ pageId, readOnly }: { pageId: string; readOnly?: boolean }) => (
      <MockText accessibilityHint={readOnly === true ? "read-only" : "editable"}>
        {`editor ${pageId}`}
      </MockText>
    ),
  };
});

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

const at = "2026-11-26T12:00:00Z";

const item = (id: string, kind: string, title: string): Item => ({
  id,
  kind,
  title,
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
});

const mine = item("n1", "notebook", "Defterim");
const work = item("n2", "notebook", "İş");
const pageOf = (id: string, title: string, notebook = "n1"): NotebookPage => ({
  item: item(id, "page", title),
  notebook_id: notebook,
  process_of_item_id: null,
  placed_in: null,
});
const summaries = (...extra: Item[]): NotebookSummary[] => [
  { item: mine, is_default: true, shared: false },
  ...extra.map((notebook) => ({ item: notebook, is_default: false, shared: false })),
];
const notebook = (of: Item, pages: NotebookPage[] = []): Notebook => ({
  item: of,
  is_default: of.id === "n1",
  pages,
});

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

beforeEach(async () => {
  setWidth(750);
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("notebook names (Y1)", () => {
  it("requires a name within the item limit", () => {
    expect(titleError("  ")).toBe("required");
    expect(titleError("x".repeat(TITLE_MAX_CHARS + 1))).toBe("tooLong");
    expect(titleError(" Defter ")).toBeNull();
  });
});

describe("notebooks screen (Y1)", () => {
  it("opens a notebook's pages and navigates to one", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, summaries(work)),
      "GET /notebooks/n1": () =>
        json(200, notebook(mine, [pageOf("p1", "Okuma notları"), pageOf("p2", "Fikirler")])),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
    });
    await open(server, "/notebooks");
    expect(await screen.findByText("Defterim")).toBeTruthy();
    expect(screen.getByText("Varsayılan")).toBeTruthy();
    // Collapsed until opened: the pages are fetched on demand.
    expect(screen.queryByText("Okuma notları")).toBeNull();
    expect(server.calls.some((call) => call.path === "/notebooks/n1")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Defterim defterini aç" }));
    expect(await screen.findByText("Fikirler")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Defterim defterini kapat" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("link", { name: "Okuma notları" }));
    expect(await screen.findByRole("header", { name: "Okuma notları" })).toBeTruthy();
    expect(screen.getByText("editor p1")).toBeTruthy();
  });

  it("marks shared notebooks and shares one after the access preview (Y2, V7)", async () => {
    const pages = [pageOf("p1", "Okuma notları", "n2")];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () =>
        json(200, [
          { item: mine, is_default: true, shared: false },
          { item: work, is_default: false, shared: true },
        ]),
      "GET /items/n2": () => json(200, work),
      "GET /access/items/n2/explanation": () =>
        json(200, { permissions: ["view"], reasons: [{ kind: "owner" }] }),
      "GET /items/n2/tags": () => json(200, []),
      "GET /items/n2/links": () => json(200, []),
      "GET /notebooks/n2": () => json(200, notebook(work, pages)),
      "GET /items/n2/members": () =>
        json(200, {
          members: [{ user_id: "u1", display_name: "Ali", roles: ["owner"], via_goal: false }],
          pending: [],
          can_manage: true,
          synced_with: [],
        }),
      "GET /friends": () => json(200, [{ user_id: "u2", display_name: "Ayşe", since: at }]),
      "POST /access/preview": () =>
        json(200, {
          items: [{ item_id: "p1", kind: "page", title: "Plan", new_viewers: ["u2"] }],
          people: [{ id: "u2", display_name: "Ayşe" }],
        }),
      "POST /items/n2/invitations": () => json(201, {}),
    });
    await open(server, "/notebooks");
    expect(await screen.findByText("İş")).toBeTruthy();
    // Only the notebook someone else is in carries the badge.
    expect(screen.getAllByText("Ortak")).toHaveLength(1);
    await fireEvent.press(screen.getByRole("button", { name: "İş defterini paylaş" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Üye ekle" }));
    await fireEvent.press(await screen.findByRole("radio", { name: "Düzenleyici" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "Davet et (1)" }));
    // V7: who will see what is shown first; nothing is sent before confirming.
    expect(await screen.findByText("Sayfa · Plan")).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/items/n2/invitations")).toBe(false);
    expect(server.calls.find((c) => c.path === "/access/preview")?.body).toEqual({
      action: "add_member",
      item_id: "n2",
      user_id: "u2",
      role: "editor",
    });
    await fireEvent.press(screen.getByRole("button", { name: "Davet et" }));
    await waitFor(() => {
      expect(server.calls.find((c) => c.path === "/items/n2/invitations")?.body).toEqual({
        to_user: "u2",
        role: "editor",
      });
    });
  });

  it("creates a notebook after checking the name, then a page in it", async () => {
    let created = false;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, created ? summaries(work) : summaries()),
      "POST /notebooks": () => {
        created = true;
        return json(201, notebook(work));
      },
      "GET /notebooks/n2": () => json(200, notebook(work)),
      "POST /notebooks/n2/pages": () => json(201, pageOf("p9", "Toplantılar", "n2")),
      "GET /pages/p9": () => json(200, pageOf("p9", "Toplantılar", "n2")),
    });
    await open(server, "/notebooks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni defter" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(screen.getByText("Bu alan gerekli.")).toBeTruthy();
    expect(server.calls.some((call) => call.method === "POST")).toBe(false);
    await fireEvent.changeText(screen.getByLabelText("Ad"), "  İş ");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    // The new notebook opens, empty.
    expect(await screen.findByText("Bu defterde henüz sayfa yok.")).toBeTruthy();
    expect(
      server.calls.find((call) => call.path === "/notebooks" && call.method === "POST")?.body,
    ).toEqual({ title: "İş" });

    await fireEvent.press(screen.getByRole("button", { name: "İş defterine sayfa ekle" }));
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Toplantılar");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Toplantılar" })).toBeTruthy();
    expect(server.calls.find((call) => call.path === "/notebooks/n2/pages")?.body).toEqual({
      title: "Toplantılar",
    });
  });

  it("renames a notebook and deletes one only after confirming; the default stays", async () => {
    let list = summaries(work);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, list),
      "PATCH /items/n2": (call) => {
        const renamed = { ...work, title: (call.body as { title: string }).title };
        list = summaries(renamed);
        return json(200, renamed);
      },
      "DELETE /items/n2": () => {
        list = summaries();
        return json(204);
      },
      "GET /access/items/n2/explanation": () =>
        json(200, {
          permissions: ["view", "edit", "share", "link", "manage", "delete"],
          reasons: [{ kind: "owner" }],
        }),
    });
    await open(server, "/notebooks");
    expect(await screen.findByText("İş")).toBeTruthy();
    // The default notebook cannot be deleted.
    expect(screen.queryByRole("button", { name: "Defterim defterini sil" })).toBeNull();

    await fireEvent.press(screen.getByRole("button", { name: "İş adını değiştir" }));
    expect(screen.getByLabelText("Ad").props.value).toBe("İş");
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Ofis");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(await screen.findByText("Ofis")).toBeTruthy();
    expect(server.calls.find((call) => call.method === "PATCH")?.body).toEqual({ title: "Ofis" });

    await fireEvent.press(screen.getByRole("button", { name: "Ofis defterini sil" }));
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Çöpe at" }));
    await waitFor(() => {
      expect(screen.queryByText("Ofis")).toBeNull();
    });
    expect(server.calls.some((call) => call.method === "DELETE" && call.path === "/items/n2")).toBe(
      true,
    );
  });
});

describe("page screen", () => {
  it("renames a page and moves it to the trash", async () => {
    let current = pageOf("p1", "Okuma notları");
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, current),
      "PATCH /items/p1": (call) => {
        current = pageOf("p1", (call.body as { title: string }).title);
        return json(200, current.item);
      },
      "DELETE /items/p1": () => json(204),
      "GET /notebooks": () => json(200, summaries()),
      "GET /access/items/p1/explanation": () =>
        json(200, {
          permissions: ["view", "edit", "share", "link", "manage", "delete"],
          reasons: [{ kind: "owner" }],
        }),
    });
    await open(server, "/pages/p1");
    expect(await screen.findByRole("header", { name: "Okuma notları" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Yeniden adlandır" }));
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Kitaplar");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(await screen.findByRole("header", { name: "Kitaplar" })).toBeTruthy();

    await fireEvent.press(screen.getByRole("button", { name: "Sil" }));
    await fireEvent.press(screen.getByRole("button", { name: "Çöpe at" }));
    expect(await screen.findByRole("button", { name: "Yeni defter" })).toBeTruthy();
    expect(server.calls.some((call) => call.method === "DELETE" && call.path === "/items/p1")).toBe(
      true,
    );
  });

  it("hides delete from an editor and explains a refused delete (V6, T7.7.5)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Ortak not")),
      "GET /access/items/p1/explanation": () =>
        json(200, { permissions: ["view", "edit"], reasons: [{ kind: "editor" }] }),
    });
    await open(server, "/pages/p1");
    expect(await screen.findByRole("header", { name: "Ortak not" })).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/access/items/p1/explanation")).toBe(true);
    });
    expect(screen.queryByRole("button", { name: "Sil" })).toBeNull();
    expect(screen.getByRole("button", { name: "Yeniden adlandır" })).toBeTruthy();
    // An editor edits (V3).
    expect(screen.getByText("editor p1").props.accessibilityHint).toBe("editable");
  });

  it("opens read-only for someone who may only view it (V3)", async () => {
    const permissions = ["view"];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Görev notu")),
      "GET /items/p1/links": () => json(200, []),
      "GET /access/items/p1/explanation": () =>
        json(200, { permissions, reasons: [{ kind: "linked", item_id: "t1" }] }),
    });
    await open(server, "/pages/p1");
    await waitFor(() => {
      expect(screen.getByText("editor p1").props.accessibilityHint).toBe("read-only");
    });
    expect(screen.queryByRole("button", { name: "Yeniden adlandır" })).toBeNull();
  });

  it("says when a page is not there", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/zz": () => json(404, { code: "not_found", message: "not found" }),
    });
    await open(server, "/pages/zz");
    expect(await screen.findByText(i18n.t("items.detail.notFound"))).toBeTruthy();
  });
});

describe("page sharing and moves (Y7, Y8)", () => {
  const owned = ["view", "edit", "share", "link", "manage", "delete"];
  const shared = (title: string, placedIn: string | null): NotebookPage => ({
    item: { ...item("p9", "page", title), owner: { type: "user", user_id: "u9" } },
    notebook_id: "n9",
    process_of_item_id: null,
    placed_in: placedIn,
  });

  it("offers notebooks the page can go to: the owner's, or the reader's private ones", () => {
    const work = { item: item("n2", "notebook", "İş"), is_default: false, shared: true };
    const theirs = {
      item: { ...item("n7", "notebook", "Onun"), owner: { type: "user" as const, user_id: "u9" } },
      is_default: false,
      shared: false,
    };
    const all = [...summaries(), work, theirs];
    const ids = (list: NotebookSummary[]) => list.map((n) => n.item.id);
    expect(ids(moveTargets(all, pageOf("p1", "Not"), true, "u1"))).toEqual(["n2"]);
    // Someone it was shared with: only their own notebooks nobody else is in, not where it is.
    expect(ids(moveTargets(all, shared("Not", "n1"), false, "u1"))).toEqual([]);
    const reading = { item: item("n3", "notebook", "Okuma"), is_default: false, shared: false };
    expect(ids(moveTargets([...all, reading], shared("Not", "n1"), false, "u1"))).toEqual(["n3"]);
  });

  it("warns before the owner moves a page into a shared notebook and out of one", async () => {
    let current = pageOf("p1", "Plan");
    let preview: unknown = {
      items: [{ item_id: "p1", kind: "page", title: "Plan", new_viewers: ["u2"] }],
      people: [{ id: "u2", display_name: "Ayşe" }],
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, current),
      "GET /items/p1/links": () => json(200, []),
      "GET /access/items/p1/explanation": () => json(200, { permissions: owned, reasons: [] }),
      "GET /notebooks": () =>
        json(200, [
          ...summaries(),
          { item: item("n2", "notebook", "Ekip"), is_default: false, shared: true },
        ]),
      "POST /access/preview": () => json(200, preview),
      "PUT /pages/p1/notebook": (call) => {
        current = pageOf("p1", "Plan", (call.body as { notebook_id: string }).notebook_id);
        return json(200, current);
      },
    });
    await open(server, "/pages/p1");
    expect(await screen.findByRole("button", { name: "Plan sayfasını paylaş" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Plan sayfasını taşı" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Ekip" }));
    // V7: who gains the page, before anything moves.
    expect(await screen.findByText("Ayşe")).toBeTruthy();
    expect(server.calls.find((call) => call.path === "/access/preview")?.body).toEqual({
      action: "move_page",
      page_id: "p1",
      notebook_id: "n2",
    });
    expect(server.calls.some((call) => call.method === "PUT")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Taşı" }));
    await waitFor(() => {
      expect(server.calls.find((call) => call.method === "PUT")?.body).toEqual({
        notebook_id: "n2",
      });
    });

    // Out again: who loses it is named (Y8).
    preview = {
      items: [],
      people: [],
      losing: [{ item_id: "p1", kind: "page", title: "Plan", new_viewers: ["u2"] }],
      losing_people: [{ id: "u2", display_name: "Ayşe" }],
    };
    await fireEvent.press(await screen.findByRole("button", { name: "Plan sayfasını taşı" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Defterim" }));
    expect(await screen.findByText(i18n.t("share.losingPeople"))).toBeTruthy();
    expect(screen.getByText("Ayşe")).toBeTruthy();
  });

  it("lets someone a page was shared with move it among their private notebooks, unasked", async () => {
    let current = shared("Paylaşılan", "n1");
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p9": () => json(200, current),
      "GET /items/p9/links": () => json(200, []),
      "GET /items/p9/members": () =>
        json(200, { members: [], pending: [], can_manage: false, synced_with: [] }),
      "GET /access/items/p9/explanation": () =>
        json(200, { permissions: ["view", "edit"], reasons: [{ kind: "editor" }] }),
      "GET /notebooks": () =>
        json(200, [
          ...summaries(),
          { item: item("n3", "notebook", "Okuma"), is_default: false, shared: false },
          { item: item("n4", "notebook", "Ortak"), is_default: false, shared: true },
        ]),
      // A placement opens nothing, so there is nothing to warn about.
      "POST /access/preview": () => json(200, { items: [], people: [] }),
      "PUT /pages/p9/notebook": () => {
        current = shared("Paylaşılan", "n3");
        return json(200, current);
      },
    });
    await open(server, "/pages/p9");
    await fireEvent.press(await screen.findByRole("button", { name: "Paylaşılan sayfasını taşı" }));
    expect(await screen.findByRole("button", { name: "Okuma" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Ortak" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Paylaşılan sayfasını paylaş" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Okuma" }));
    await waitFor(() => {
      expect(server.calls.find((call) => call.method === "PUT")?.body).toEqual({
        notebook_id: "n3",
      });
    });
    expect(screen.queryByText(i18n.t("share.title"))).toBeNull();
  });
});

describe("page links (B1, V4, V7)", () => {
  const task = item("t1", "task", "Taşınma");
  const explanation = (permissions: string[]) => ({ permissions, reasons: [] });

  it("shows each result's kind and links without a warning when nobody gains access (UX2, V7)", async () => {
    let links: unknown[] = [];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, links),
      "GET /access/items/p1/explanation": () =>
        json(200, explanation(["view", "edit", "share", "link", "manage", "delete"])),
      "GET /items/filter": () =>
        json(200, {
          items: [task, item("g1", "goal", "Taşınma"), item("r1", "routine", "Koşu")],
          next_cursor: null,
        }),
      "POST /access/preview": () => json(200, { items: [], people: [] }),
      "PUT /items/p1/links/g1": () => {
        links = [
          { id: "l1", direction: "outgoing", item: item("g1", "goal", "Taşınma"), created_at: at },
        ];
        return json(200, links[0]);
      },
    });
    await open(server, "/pages/p1");
    await fireEvent.press(await screen.findByRole("button", { name: "Nesneye bağla" }));
    // A task and a goal with the same name are told apart by their kind.
    expect(await screen.findByRole("button", { name: "Görev bağla: Taşınma" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Rutin bağla: Koşu" })).toBeTruthy();
    expect(screen.getByText("Hedef")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Hedef bağla: Taşınma" }));
    await waitFor(() => {
      expect(
        server.calls.some((call) => call.method === "PUT" && call.path === "/items/p1/links/g1"),
      ).toBe(true);
    });
    expect(screen.queryByText("Paylaşımı onayla")).toBeNull();
    expect(screen.queryByText("Yeni erişim kazanacak kişiler:")).toBeNull();
  });

  it("shows who gains access before linking, and links only after approval", async () => {
    let links: unknown[] = [];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, links),
      "GET /access/items/p1/explanation": () =>
        json(200, explanation(["view", "edit", "share", "link", "manage", "delete"])),
      "GET /items/filter": () =>
        json(200, { items: [task, item("n9", "notebook", "Defter")], next_cursor: null }),
      "POST /access/preview": () =>
        json(200, {
          items: [{ item_id: "p1", kind: "page", title: "Plan", new_viewers: ["u2"] }],
          people: [{ id: "u2", display_name: "Ayşe" }],
        }),
      "PUT /items/p1/links/t1": () => {
        links = [{ id: "l1", direction: "outgoing", item: task, created_at: at }];
        return json(200, links[0]);
      },
    });
    await open(server, "/pages/p1");
    await fireEvent.press(await screen.findByRole("button", { name: "Nesneye bağla" }));
    // Notebooks are not offered (B1).
    expect(await screen.findByRole("button", { name: "Görev bağla: Taşınma" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Defter bağla: Defter" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Görev bağla: Taşınma" }));
    // V7: the people who would gain access, before anything changes.
    expect(await screen.findByText("Ayşe")).toBeTruthy();
    expect(server.calls.find((call) => call.path === "/access/preview")?.body).toEqual({
      action: "link",
      page_id: "p1",
      item_id: "t1",
    });
    expect(server.calls.some((call) => call.method === "PUT")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Bağla" }));
    expect(await screen.findByText("Taşınma")).toBeTruthy();
    expect(
      server.calls.some((call) => call.method === "PUT" && call.path === "/items/p1/links/t1"),
    ).toBe(true);
  });

  it("says who will not see the linked item, and offers the owner to add them (V3)", async () => {
    let links: unknown[] = [];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, links),
      "GET /access/items/p1/explanation": () =>
        json(200, explanation(["view", "edit", "share", "link", "manage", "delete"])),
      "GET /access/items/t1/explanation": () =>
        json(200, explanation(["view", "edit", "share", "link", "manage", "delete"])),
      "GET /items/filter": () => json(200, { items: [task], next_cursor: null }),
      "POST /access/preview": () =>
        json(200, { items: [], people: [], not_seeing: [{ id: "u2", display_name: "Ayşe" }] }),
      "PUT /items/p1/links/t1": () => {
        links = [{ id: "l1", direction: "outgoing", item: task, created_at: at }];
        return json(200, links[0]);
      },
    });
    await open(server, "/pages/p1");
    await fireEvent.press(await screen.findByRole("button", { name: "Nesneye bağla" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Görev bağla: Taşınma" }));
    // Nobody gains access, but the dialog still opens: Ayşe will not see the task.
    expect(
      await screen.findByText(
        "Bu kişiler sayfayı görüyor ama bağlanan Görev · Taşınma nesnesini göremeyecek:",
      ),
    ).toBeTruthy();
    expect(screen.getByText("Ayşe")).toBeTruthy();
    expect(server.calls.some((call) => call.method === "PUT")).toBe(false);
    // The task's owner may add her: it links, then opens the task.
    await fireEvent.press(await screen.findByRole("button", { name: "Göreve ekle" }));
    await waitFor(() => {
      expect(
        server.calls.some((call) => call.method === "PUT" && call.path === "/items/p1/links/t1"),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(server.calls.some((call) => call.path.endsWith("/t1") && call.method === "GET")).toBe(
        true,
      );
    });
  });

  it("does not offer adding to an item the person linking does not own (V3, V5)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, []),
      "GET /access/items/p1/explanation": () =>
        json(200, explanation(["view", "edit", "share", "link", "manage", "delete"])),
      "GET /access/items/t1/explanation": () => json(200, explanation(["view", "edit"])),
      "GET /items/filter": () => json(200, { items: [task], next_cursor: null }),
      "POST /access/preview": () =>
        json(200, { items: [], people: [], not_seeing: [{ id: "u2", display_name: "Ayşe" }] }),
    });
    await open(server, "/pages/p1");
    await fireEvent.press(await screen.findByRole("button", { name: "Nesneye bağla" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Görev bağla: Taşınma" }));
    expect(await screen.findByText("Ayşe")).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((call) => call.path === "/access/items/t1/explanation")).toBe(true);
    });
    expect(screen.queryByRole("button", { name: "Göreve ekle" })).toBeNull();
    expect(screen.getByRole("button", { name: "Bağla" })).toBeTruthy();
  });

  it("tells an editor that only the owner links the page (V4)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, []),
      "GET /access/items/p1/explanation": () => json(200, explanation(["view", "edit"])),
    });
    await open(server, "/pages/p1");
    await fireEvent.press(await screen.findByRole("button", { name: "Nesneye bağla" }));
    expect(await screen.findByText("Yalnız sayfanın sahibi bağlayabilir.")).toBeTruthy();
    expect(screen.queryByText("Sayfayı bağla")).toBeNull();
    expect(server.calls.some((call) => call.path === "/items/filter")).toBe(false);
  });

  it("puts linked items, members and who is here in one bar above the editor (Y9)", async () => {
    const goal = item("g1", "goal", "Ev");
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      // V9: the server lists only links the viewer can see; the bar shows exactly those.
      "GET /items/p1/links": () =>
        json(200, [{ id: "l1", direction: "outgoing", item: goal, created_at: at }]),
      "GET /access/items/p1/explanation": () => json(200, explanation(["view", "edit"])),
      "GET /items/n1/members": () =>
        json(200, {
          members: [
            { user_id: "u1", display_name: "Ömer", roles: ["owner"], via_goal: false },
            { user_id: "u2", display_name: "Ayşe", roles: ["editor"], via_goal: false },
          ],
          pending: [],
          can_manage: true,
          synced_with: [],
        }),
    });
    await open(server, "/pages/p1");
    const bar = await screen.findByTestId("page-bar");
    expect(await within(bar).findByRole("link", { name: "Hedef aç: Ev" })).toBeTruthy();
    // The viewer has the page open; Ayşe has not opened it.
    expect(await within(bar).findByLabelText("Ömer (sen), şu an sayfada")).toBeTruthy();
    expect(within(bar).getAllByLabelText("Ayşe").length).toBeGreaterThan(0);
    expect(within(bar).queryByLabelText("Ayşe, şu an sayfada")).toBeNull();
    expect(screen.queryByText("Bağlı nesneler")).toBeNull();
    await fireEvent.press(within(bar).getByRole("link", { name: "Hedef aç: Ev" }));
    await waitFor(() => {
      expect(server.calls.some((call) => call.path === "/goals/g1")).toBe(true);
    });
  });

  it("lists someone in both the notebook and the page once (Y7)", () => {
    const ayse = { user_id: "u2", display_name: "Ayşe" };
    expect(pagePeople([ayse, ayse], [], "u1").map((p) => p.id)).toEqual(["u2"]);
  });

  it("marks a member who has the page open and lists a visitor through a link (Y3)", () => {
    const members = [
      { user_id: "u1", display_name: "Ömer" },
      { user_id: "u2", display_name: "Ayşe" },
    ];
    const present = [
      { id: "u2", name: "Ayşe", color: "#000", self: false },
      { id: "u3", name: "Can", color: "#000", self: false },
      { id: "u1", name: "Ömer", color: "#000", self: true },
    ];
    expect(pagePeople(members, present, "u1")).toEqual([
      { id: "u1", name: "Ömer", here: true },
      { id: "u2", name: "Ayşe", here: true },
      { id: "u3", name: "Can", here: true },
    ]);
    expect(pagePeople(members, [], "u1")).toEqual([
      { id: "u1", name: "Ömer", here: true },
      { id: "u2", name: "Ayşe", here: false },
    ]);
    // Someone who cannot see the notebook's members still sees who is here.
    expect(pagePeople([], present, "u1")).toEqual([
      { id: "u2", name: "Ayşe", here: true },
      { id: "u3", name: "Can", here: true },
    ]);
  });

  it("offers a viewer no linking and nobody without LINK unlinking (V4)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /pages/p1": () => json(200, pageOf("p1", "Ortak sayfa")),
      "GET /items/p1/links": () =>
        json(200, [{ id: "l1", direction: "outgoing", item: task, created_at: at }]),
      "GET /access/items/p1/explanation": () => json(200, explanation(["view"])),
    });
    await open(server, "/pages/p1");
    expect(await screen.findByText("Taşınma")).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((call) => call.path === "/access/items/p1/explanation")).toBe(true);
    });
    expect(screen.queryByRole("button", { name: "Nesneye bağla" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Taşınma bağlantısını kaldır" })).toBeNull();
  });
});

describe("notebook workspace on wide screens (Y1, T7.6.13)", () => {
  const workspace = () =>
    fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, summaries(work)),
      "GET /notebooks/n1": () =>
        json(200, notebook(mine, [pageOf("p1", "Okuma notları"), pageOf("p2", "Fikirler")])),
      "GET /notebooks/n2": () => json(200, notebook(work, [pageOf("p3", "Toplantı", "n2")])),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /pages/p3": () => json(200, pageOf("p3", "Toplantı", "n2")),
      "GET /items/p1/links": () => json(200, []),
      "GET /items/p3/links": () => json(200, []),
      "GET /access/items/p1/explanation": () => json(200, { permissions: [], reasons: [] }),
      "GET /access/items/p3/explanation": () => json(200, { permissions: [], reasons: [] }),
    });

  it("lists the notebook's pages beside the open page and switches notebooks", async () => {
    setWidth(1280);
    const server = workspace();
    await open(server, "/notebooks?nb=n1");
    expect(await screen.findByTestId("notebook-menu")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Defter değiştir: Defterim" })).toBeTruthy();
    expect(await screen.findByText("Soldan bir sayfa seç.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("link", { name: "Okuma notları" }));
    expect(screen).toHaveSearchParams({ nb: "n1", page: "p1" });
    expect(await screen.findByRole("header", { name: "Okuma notları" })).toBeTruthy();
    expect(await screen.findByText("editor p1")).toBeTruthy();
    expect(screen.getByRole("link", { name: "Okuma notları" })).toBeSelected();

    // The switcher lists every notebook; picking one opens its pages.
    await fireEvent.press(screen.getByRole("button", { name: "Defter değiştir: Defterim" }));
    expect(screen.getByRole("menuitem", { name: "Defterim" })).toBeSelected();
    await fireEvent.press(screen.getByRole("menuitem", { name: "İş" }));
    expect(screen).toHaveSearchParams({ nb: "n2" });
    expect(await screen.findByRole("link", { name: "Toplantı" })).toBeTruthy();
    expect(screen.queryByText("editor p1")).toBeNull();
  });

  it("searches the notebook's pages and names the open page's place (Y6, T7.8.13)", async () => {
    setWidth(1280);
    const server = workspace();
    await open(server, "/notebooks?nb=n1&page=p1");
    expect(await screen.findByRole("link", { name: "Fikirler" })).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Sayfalarda ara"), "FİK");
    expect(screen.queryByRole("link", { name: "Okuma notları" })).toBeNull();
    expect(screen.getByRole("link", { name: "Fikirler" })).toBeTruthy();
    // The open page stays open while the list is narrowed.
    expect(screen.getByText("editor p1")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Sayfalarda ara"), "yok");
    expect(screen.getByText("Aramaya uyan sayfa yok.")).toBeTruthy();
    // No right on the page beyond viewing it: no sharing and no options (V5, V6).
    expect(screen.queryByRole("button", { name: "Okuma notları sayfasını paylaş" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Sayfa seçenekleri" })).toBeNull();
  });

  it("offers the owner sharing, moving and deleting from the page's bar (Y8, Y9, V6)", async () => {
    setWidth(1280);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, summaries(work)),
      "GET /notebooks/n1": () => json(200, notebook(mine, [pageOf("p1", "Okuma notları")])),
      "GET /pages/p1": () => json(200, pageOf("p1", "Okuma notları")),
      "GET /items/p1/links": () => json(200, []),
      "GET /access/items/p1/explanation": () =>
        json(200, { permissions: ["view", "edit", "share", "link", "delete"], reasons: [] }),
      "DELETE /items/p1": () => json(204, null),
    });
    await open(server, "/notebooks?nb=n1&page=p1");
    const bar = within(await screen.findByTestId("page-bar"));
    expect(await bar.findByRole("button", { name: "Okuma notları sayfasını paylaş" })).toBeTruthy();
    expect(bar.getByRole("button", { name: "Nesneye bağla" })).toBeTruthy();
    await fireEvent.press(bar.getByRole("button", { name: "Sayfa seçenekleri" }));
    expect(screen.getByRole("menuitem", { name: "Yeniden adlandır" })).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: "Taşı" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("menuitem", { name: "Sil" }));
    // Deleting still asks first.
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);
    await fireEvent.press(await screen.findByRole("button", { name: "Çöpe at" }));
    await waitFor(() => {
      expect(server.calls.some((call) => call.method === "DELETE")).toBe(true);
    });
  });

  it("opens old page links in their notebook (Y3 untouched)", async () => {
    setWidth(1280);
    const server = workspace();
    await open(server, "/pages/p3");
    await waitFor(() => {
      expect(screen).toHavePathname("/notebooks");
    });
    expect(await screen.findByText("editor p3")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Defter değiştir: İş" })).toBeTruthy();
  });

  it("opens a page seen only through a link on its own, without its hidden notebook (T7.7.49)", async () => {
    setWidth(1280);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notebooks": () => json(200, summaries(work)),
      "GET /pages/p7": () => json(200, pageOf("p7", "Taşınma notları", "hidden")),
      "GET /items/p7/links": () => json(200, []),
      "GET /access/items/p7/explanation": () => json(200, { permissions: ["view"], reasons: [] }),
    });
    await open(server, "/pages/p7");
    expect(await screen.findByRole("header", { name: "Taşınma notları" })).toBeTruthy();
    expect(screen).toHavePathname("/pages/p7");
    expect(screen.queryByTestId("notebook-menu")).toBeNull();
    expect(server.calls.some((call) => call.path.includes("/notebooks/hidden"))).toBe(false);
  });

  it("shows nothing it cannot see: unknown notebooks and pages fall back", async () => {
    setWidth(1280);
    const server = workspace();
    await open(server, "/notebooks?nb=hidden&page=secret");
    // An id the list does not hold opens the default notebook, and no page is fetched.
    expect(await screen.findByRole("button", { name: "Defter değiştir: Defterim" })).toBeTruthy();
    expect(await screen.findByText("Soldan bir sayfa seç.")).toBeTruthy();
    expect(server.calls.some((call) => call.path.includes("hidden"))).toBe(false);
    expect(server.calls.some((call) => call.path.includes("secret"))).toBe(false);
  });

  it("reads the remembered notebook defensively", () => {
    expect(parseLastOpened(null)).toBeNull();
    expect(parseLastOpened("nope")).toBeNull();
    expect(parseLastOpened(JSON.stringify({ nb: "" }))).toBeNull();
    expect(parseLastOpened(JSON.stringify({ nb: "n1", page: null }))).toEqual({ nb: "n1" });
    expect(parseLastOpened(JSON.stringify({ nb: "n1", page: "p1" }))).toEqual({
      nb: "n1",
      page: "p1",
    });
  });
});
