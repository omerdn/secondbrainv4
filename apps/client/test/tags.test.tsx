import type { Item, Tag } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { i18n } from "@/lib/i18n";
import { attachTags, toggledTag } from "@/lib/tags";

import {
  apiError,
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-05-01T12:00:00Z";

const tag = (id: string, name: string): Tag => ({
  id,
  name,
  team_id: null,
  color: null,
  created_at: at,
  updated_at: at,
});

const item = (id: string, title: string): Item => ({
  id,
  kind: "task",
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

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

const mutations = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("team tags (E3, T5.1.4)", () => {
  it("draws team tags in the team's style in the same list, fetching teams only then", async () => {
    const team = { ...tag("t", "Sprint"), team_id: "team-1" };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /tags": () => json(200, [tag("a", "İş"), team]),
      "GET /teams": () =>
        json(200, [
          {
            id: "team-1",
            name: "Ekip",
            color: "#22c55e",
            logo_url: null,
            role: "member",
            created_at: at,
          },
        ]),
    });
    await open(server, "/tags");
    expect(await screen.findByText("# Sprint")).toBeTruthy();
    expect(screen.getByText("İş")).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((call) => call.path === "/teams")).toBe(true);
    });
  });

  it("does not ask for teams when every tag is personal", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /tags": () => json(200, [tag("a", "İş")]),
    });
    await open(server, "/tags");
    expect(await screen.findByText("İş")).toBeTruthy();
    expect(server.calls.some((call) => call.path === "/teams")).toBe(false);
  });
});

describe("tag management (E4, T7.5.3)", () => {
  const team = { ...tag("t", "Sprint"), team_id: "team-1" };
  const routes = {
    "GET /me": () => json(200, user),
    "GET /tags": () => json(200, [tag("a", "İş"), team]),
    "GET /teams": () =>
      json(200, [
        {
          id: "team-1",
          name: "Ekip",
          color: "#22c55e",
          logo_url: null,
          role: "member",
          created_at: at,
        },
      ]),
  };

  it("lists personal and team tags together, team tags managed in the team", async () => {
    await open(fakeServer(routes), "/tags");
    expect(await screen.findByText("# Sprint")).toBeTruthy();
    expect(screen.getByText("İş")).toBeTruthy();
    expect(screen.getByRole("button", { name: "İş etiketini düzenle" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "İş etiketini sil" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Sprint etiketini sil" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Sprint etiketini takım ayarlarında yönet" }),
    ).toBeTruthy();
  });

  it("creates a personal tag with a color", async () => {
    const server = fakeServer({ ...routes, "POST /tags": () => json(201, tag("n", "Ev")) });
    await open(server, "/tags");
    await fireEvent.changeText(await screen.findByLabelText("Yeni etiket"), " Ev ");
    await fireEvent.press(screen.getAllByRole("radio", { name: "Renk #22c55e" })[0]!);
    await fireEvent.press(screen.getByRole("button", { name: "Etiket oluştur" }));
    await waitFor(() => {
      expect(mutations(server.calls)).toEqual(["POST /tags"]);
    });
    expect(server.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Ev",
      color: "#22c55e",
    });
  });

  it("explains a taken name", async () => {
    await open(fakeServer({ ...routes, "POST /tags": () => apiError(409, "conflict") }), "/tags");
    await fireEvent.changeText(await screen.findByLabelText("Yeni etiket"), "İş");
    await fireEvent.press(screen.getByRole("button", { name: "Etiket oluştur" }));
    expect(await screen.findByText("Bu adda bir etiketin var.")).toBeTruthy();
  });

  it("renames a tag and clears its color", async () => {
    const colored = { ...tag("a", "İş"), color: "#ef4444" };
    const server = fakeServer({
      ...routes,
      "GET /tags": () => json(200, [colored]),
      "PATCH /tags/a": () => json(200, { ...colored, name: "Çalışma", color: null }),
    });
    await open(server, "/tags");
    await fireEvent.press(await screen.findByRole("button", { name: "İş etiketini düzenle" }));
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Çalışma");
    // The new-tag form comes first; the edited row's swatches come last.
    await fireEvent.press(screen.getAllByRole("radio", { name: "Renksiz" }).at(-1)!);
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => {
      expect(mutations(server.calls)).toEqual(["PATCH /tags/a"]);
    });
    expect(server.calls.find((call) => call.method === "PATCH")?.body).toEqual({
      name: "Çalışma",
      color: "",
    });
  });

  it("deletes a tag only after confirming", async () => {
    const server = fakeServer({ ...routes, "DELETE /tags/a": () => json(204, null) });
    await open(server, "/tags");
    await fireEvent.press(await screen.findByRole("button", { name: "İş etiketini sil" }));
    expect(mutations(server.calls)).toEqual([]);
    await fireEvent.press(screen.getByRole("button", { name: "Silmeyi onayla" }));
    await waitFor(() => {
      expect(mutations(server.calls)).toEqual(["DELETE /tags/a"]);
    });
  });

  it("explains an empty list", async () => {
    await open(
      fakeServer({ "GET /me": () => json(200, user), "GET /tags": () => json(200, []) }),
      "/tags",
    );
    expect(await screen.findByText("Henüz etiketin yok")).toBeTruthy();
  });

  it("offers a retry when the list fails", async () => {
    let fail = true;
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /tags": () => (fail ? apiError(403, "forbidden") : json(200, [tag("a", "İş")])),
      }),
      "/tags",
    );
    const retry = await screen.findByRole("button", { name: "Tekrar dene" });
    fail = false;
    await fireEvent.press(retry);
    expect(await screen.findByText("İş")).toBeTruthy();
  });
});

describe("tag picker", () => {
  function picker(extra: Record<string, () => Response> = {}) {
    let attached: Tag[] = [tag("a", "İş")];
    const all = [tag("a", "İş"), tag("b", "Ev")];
    return fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/i1": () => json(200, item("i1", "Rapor yaz")),
      "GET /access/items/i1/explanation": () =>
        json(200, { permissions: ["view"], reasons: [{ kind: "owner" }] }),
      "GET /items/i1/links": () => json(200, []),
      "GET /items/i1/tags": () => json(200, attached),
      "GET /tags": () => json(200, all),
      "PUT /items/i1/tags/b": () => {
        attached = [...attached, tag("b", "Ev")];
        return new Response(null, { status: 204 });
      },
      "DELETE /items/i1/tags/a": () => {
        attached = attached.filter((t) => t.id !== "a");
        return new Response(null, { status: 204 });
      },
      "POST /tags": () => {
        all.push(tag("c", "Yeni"));
        return json(201, tag("c", "Yeni"));
      },
      "PUT /items/i1/tags/c": () => {
        attached = [...attached, tag("c", "Yeni")];
        return new Response(null, { status: 204 });
      },
      ...extra,
    });
  }

  const openPicker = async (server: ReturnType<typeof fakeServer>) => {
    await open(server, "/items/i1");
    await fireEvent.press(await screen.findByRole("button", { name: "Etiketleri düzenle" }));
    await screen.findByRole("header", { name: "Etiketler" });
  };

  it("attaches and detaches with an idempotency key", async () => {
    const server = picker();
    await openPicker(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Ev" }));
    await waitFor(() => {
      expect(mutations(server.calls)).toEqual(["PUT /items/i1/tags/b"]);
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Ev", selected: true })).toBeTruthy();
    });
    await fireEvent.press(screen.getByRole("button", { name: "İş", selected: true }));
    await waitFor(() => {
      expect(mutations(server.calls)).toContain("DELETE /items/i1/tags/a");
    });
    const writes = server.calls.filter((call) => call.method !== "GET");
    for (const call of writes) {
      expect(call.headers["Idempotency-Key"] ?? call.headers["idempotency-key"]).toBeTruthy();
    }
  });

  it("creates a tag and attaches it", async () => {
    const server = picker();
    await openPicker(server);
    await fireEvent.changeText(screen.getByLabelText("Yeni etiket"), "  Yeni ");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur ve tak" }));
    await waitFor(() => {
      expect(mutations(server.calls)).toEqual(["POST /tags", "PUT /items/i1/tags/c"]);
    });
    expect(server.calls.find((call) => call.method === "POST")?.body).toEqual({ name: "Yeni" });
  });

  it("explains a taken name", async () => {
    const server = picker({ "POST /tags": () => apiError(409, "conflict") });
    await openPicker(server);
    await fireEvent.changeText(screen.getByLabelText("Yeni etiket"), "İş");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur ve tak" }));
    expect(await screen.findByText("Bu adda bir etiketin var.")).toBeTruthy();
  });

  it("reports a failed change", async () => {
    const server = picker({ "PUT /items/i1/tags/b": () => apiError(409, "conflict") });
    await openPicker(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Ev" }));
    expect(await screen.findByText("İşlem yapılamadı. Tekrar dene.")).toBeTruthy();
  });

  it("is not offered for an item in the trash", async () => {
    const server = picker({
      "GET /items/i1": () => json(200, { ...item("i1", "Rapor yaz"), deleted_at: at }),
    });
    await open(server, "/items/i1");
    await screen.findByRole("header", { name: "Rapor yaz" });
    expect(screen.queryByRole("button", { name: "Etiketleri düzenle" })).toBeNull();
  });
});

describe("attaching tags to a new item (E8)", () => {
  it("derives a key per tag and reports the ones that failed", async () => {
    const keys: string[] = [];
    const api = {
      items: {
        attachTag: (_item: string, tagId: string, options?: { idempotencyKey?: string }) => {
          keys.push(options?.idempotencyKey ?? "");
          return tagId === "b" ? Promise.reject(new Error("no")) : Promise.resolve();
        },
      },
    } as unknown as Parameters<typeof attachTags>[0];
    await expect(attachTags(api, "i1", ["a", "b"], "k")).resolves.toEqual(["b"]);
    expect(keys).toEqual(["k-tag-a", "k-tag-b"]);
    await expect(attachTags(api, "i1", [], "k")).resolves.toEqual([]);
  });

  it("toggles a chosen tag", () => {
    expect(toggledTag(["a"], "b")).toEqual(["a", "b"]);
    expect(toggledTag(["a", "b"], "a")).toEqual(["b"]);
  });
});
