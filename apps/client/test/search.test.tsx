import type { Item, SearchHit, Tag } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";
import { useWindowDimensions } from "react-native";

import { type Command, matchCommands, parseQuery, splitMatch } from "@/features/search/commands";
import { i18n } from "@/lib/i18n";
import { suggestTags, TAG_SUGGESTION_LIMIT } from "@/lib/tag-filter";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

const at = "2026-11-27T09:00:00Z";
const item = (id: string, kind: string, title: string, archived = false): Item => ({
  id,
  kind,
  title,
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: archived ? at : null,
  team_visibility: null,
  deleted_at: null,
});

const hits: SearchHit[] = [
  { item: item("t1", "task", "Gitar kursu"), field: "title", snippet: null },
  { item: item("p1", "page", "Notlar"), field: "content", snippet: "yeni bir gitar teli taktım" },
  { item: item("r1", "routine", "Akor çalış", true), field: "tag", snippet: "gitarist" },
];

const tag = (id: string, name: string): Tag => ({
  id,
  name,
  team_id: null,
  color: null,
  created_at: at,
  updated_at: at,
});

const tags = [tag("a", "Okuma"), tag("b", "İş"), tag("c", "Ev")];

const searchServer = () =>
  fakeServer({
    "GET /me": () => json(200, user),
    "GET /tags": () => json(200, tags),
    "GET /tags/item-ids": () => json(200, { item_ids: [], truncated: false }),
    "GET /today": () => json(404, { error: { code: "not_found", message: "not_found" } }),
    "GET /search": (call) => {
      const q = new URL(`http://x${call.path}`).searchParams.get("q") ?? "";
      return json(200, q === "gitar" ? hits : []);
    },
    "GET /items/t1": () => json(200, item("t1", "task", "Gitar kursu")),
  });

beforeEach(async () => {
  resetCredentials();
  setWidth(1280);
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("command palette model (T7.8.16)", () => {
  const command = (id: string, label: string, suggested = false): Command => ({
    id,
    label,
    icon: "task",
    suggested,
    run: () => undefined,
  });
  const commands = [
    command("task", "Yeni görev", true),
    command("theme", "Akşam temasına geç", true),
    command("go", "Git: İstatistik"),
  ];
  const ids = (text: string) => matchCommands(commands, text, "tr").map((c) => c.id);

  it("offers the main commands first and finds the rest by the words of their names", () => {
    expect(ids("")).toEqual(["task", "theme"]);
    expect(ids(">")).toEqual(["task", "theme", "go"]);
    expect(ids("> gör")).toEqual(["task"]);
    expect(ids("görev yeni")).toEqual(["task"]);
    expect(ids("ist")).toEqual(["go"]);
    expect(ids("örev")).toEqual([]);
    expect(ids("#yeni")).toEqual([]);
  });

  it("reads the mode from the first character", () => {
    expect(parseQuery(" > tema ")).toEqual({ mode: "commands", term: "tema" });
    expect(parseQuery("#ev")).toEqual({ mode: "tags", term: "ev" });
    expect(parseQuery("ev")).toEqual({ mode: "all", term: "ev" });
  });

  it("marks the match the Turkish way", () => {
    expect(splitMatch("Gitar kursu", "gitar", "tr")).toEqual(["", "Gitar", " kursu"]);
    expect(splitMatch("Yeni İş", "iş", "tr")).toEqual(["Yeni ", "İş", ""]);
    expect(splitMatch("Notlar", "gitar", "tr")).toEqual(["Notlar", "", ""]);
  });
});

describe("tag suggestions (T7.6.10)", () => {
  it("matches names the Turkish way, leaves chosen tags out and caps the list", () => {
    expect(suggestTags(tags, "", []).matches).toEqual([]);
    expect(suggestTags(tags, "iş", []).matches.map((x) => x.id)).toEqual(["b"]);
    expect(suggestTags(tags, "OK", []).matches.map((x) => x.id)).toEqual(["a"]);
    expect(suggestTags(tags, "#", ["c"])).toEqual({ tagsOnly: true, matches: [tags[0], tags[1]] });
    expect(suggestTags(tags, " #ev ", [])).toEqual({ tagsOnly: true, matches: [tags[2]] });
    expect(suggestTags(tags, "#zz", []).matches).toEqual([]);
    const many = Array.from({ length: 20 }, (_, i) => tag(`t${i}`, `Etiket ${i}`));
    expect(suggestTags(many, "etiket", []).matches).toHaveLength(TAG_SUGGESTION_LIMIT);
  });
});

describe("global search (AR1)", () => {
  it("searches as you type and opens a result", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    expect(
      screen.getByText(
        "Başlık, açıklama, etiket ve sayfa içeriklerinde arar. # ile başlarsan yalnız etiketleri önerir.",
      ),
    ).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Ne arıyorsun?"), "gitar");
    expect(await screen.findByRole("option", { name: "Görev: Gitar kursu" })).toBeTruthy();
    expect(screen.getByText("yeni bir gitar teli taktım")).toBeTruthy();
    expect(screen.getByText("Rutin · Etiket: gitarist · Arşivde")).toBeTruthy();
    // Typing pauses before a request: one search for the whole word.
    expect(server.calls.filter((c) => c.path.startsWith("/search"))).toHaveLength(1);
    await fireEvent.press(screen.getByRole("option", { name: "Görev: Gitar kursu" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path.startsWith("/tasks/t1"))).toBe(true);
    });
  });

  it("walks the list with the arrows and runs a command with Enter (T7.8.16)", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    const field = screen.getByLabelText("Ne arıyorsun?");
    expect(screen.getByRole("option", { name: "Yeni görev" })).toBeSelected();
    await fireEvent(field, "keyPress", {
      nativeEvent: { key: "ArrowDown" },
      preventDefault: () => undefined,
    });
    expect(screen.getByRole("option", { name: "Yeni görev" })).not.toBeSelected();
    expect(screen.getByRole("option", { name: "Yeni rutin" })).toBeSelected();
    await fireEvent(field, "submitEditing");
    expect(await screen.findByText("Adım 1 / 6")).toBeTruthy();
    expect(screen.queryByTestId("palette-body")).toBeNull();
  });

  it("does not run a command while the results are still coming (T7.8.16)", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    const field = screen.getByLabelText("Ne arıyorsun?");
    await fireEvent.changeText(field, "yeni");
    expect(screen.getByRole("option", { name: "Yeni görev" })).not.toBeSelected();
    await fireEvent(field, "submitEditing");
    expect(screen.getByTestId("palette-body")).toBeTruthy();
    // No item is called that: the first command is next in line.
    expect(await screen.findByText('"yeni" için sonuç yok.')).toBeTruthy();
    expect(screen.getByRole("option", { name: "Yeni görev" })).toBeSelected();
  });

  it("chooses tags from search and keeps them in step with the strip (T7.6.10)", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    await fireEvent.changeText(screen.getByLabelText("Ne arıyorsun?"), "#ok");
    await fireEvent.press(await screen.findByRole("button", { name: "Okuma etiketiyle süz" }));
    // A leading # searches tags only: no item search goes out.
    expect(server.calls.filter((c) => c.path.startsWith("/search"))).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Okuma etiketine göre süz" })).toBeSelected();
    expect(screen.queryByRole("button", { name: "Okuma etiketiyle süz" })).toBeNull();

    await fireEvent.press(screen.getByRole("button", { name: "Okuma etiketini filtreden çıkar" }));
    expect(screen.getByRole("button", { name: "Okuma etiketine göre süz" })).not.toBeSelected();
    await fireEvent.changeText(screen.getByLabelText("Ne arıyorsun?"), "#zz");
    expect(screen.getByText("Bu adla bir etiketin yok.")).toBeTruthy();
  });

  it("shows the strip's choice in search and lets it go there", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "İş etiketine göre süz" }));
    await fireEvent.press(screen.getByRole("button", { name: "Ara" }));
    await fireEvent.press(screen.getByRole("button", { name: "İş etiketini filtreden çıkar" }));
    expect(screen.getByRole("button", { name: "İş etiketine göre süz" })).not.toBeSelected();
  });

  it("says when nothing matches", async () => {
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    await fireEvent.changeText(screen.getByLabelText("Ne arıyorsun?"), "zümrüt");
    expect(await screen.findByText('"zümrüt" için sonuç yok.')).toBeTruthy();
  });

  it("has a touch entry on phones", async () => {
    setWidth(390);
    const server = searchServer();
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    expect(screen.queryByTestId("sidebar")).toBeNull();
    await fireEvent.press(await screen.findByRole("button", { name: "Ara" }));
    expect(screen.getByLabelText("Ne arıyorsun?")).toBeTruthy();
  });
});
