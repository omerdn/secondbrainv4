import type { Item, Subtask, Task } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  createRequest,
  datesPatch,
  draftErrors,
  draftOf,
  emptyDraft,
  itemPatch,
  daysLate,
  moveToToday,
  quickDueDays,
} from "@/features/tasks/model";
import { addDays, isDay } from "@/lib/dates";
import { i18n } from "@/lib/i18n";

import {
  apiError,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp, toSummary } from "./support/router";

const at = "2026-11-23T12:00:00Z";

const item: Item = {
  id: "t1",
  kind: "task",
  title: "Raporu yaz",
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
};

const subtask = (id: string, title: string, done = false): Subtask => ({
  id,
  task_id: "t1",
  title,
  position: 0,
  done_at: done ? at : null,
  done_by: done ? "u1" : null,
  assignee_ids: [],
});

const task: Task = {
  item,
  start_date: "2026-11-01",
  due_date: null,
  subtasks: [subtask("s1", "Taslak"), subtask("s2", "Gözden geçir", true)],
  tags: [],
  pages: [],
  member_ids: ["u1"],
};

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

const routes = {
  "GET /me": () => json(200, user),
  "GET /tasks/t1": () => json(200, task),
  "GET /items/t1/tags": () => json(200, []),
};

const mutation = (server: ReturnType<typeof fakeServer>) =>
  server.calls.filter((call) => call.method !== "GET");

/** The form's save button comes first, an open subtask editor's after it. */
const saveButton = (which: "first" | "last") => {
  const buttons = screen.getAllByRole("button", { name: "Kaydet" });
  const button = which === "first" ? buttons[0] : buttons[buttons.length - 1];
  if (button === undefined) {
    throw new Error("no save button");
  }
  return button;
};

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("quick due days (T7.8.14)", () => {
  it("offers the coming Saturday only when it is neither today nor tomorrow", () => {
    // 2026-12-07 is a Monday.
    expect(quickDueDays("2026-12-07")).toEqual([
      { key: "today", day: "2026-12-07" },
      { key: "tomorrow", day: "2026-12-08" },
      { key: "weekend", day: "2026-12-12" },
    ]);
    expect(quickDueDays("2026-12-10").at(-1)).toEqual({ key: "weekend", day: "2026-12-12" });
    for (const day of ["2026-12-11", "2026-12-12", "2026-12-13"]) {
      expect(quickDueDays(day).map(({ key }) => key)).toEqual(["today", "tomorrow"]);
    }
  });
});

describe("task panel (UX3, T7.8.15)", () => {
  it("is late only after the due day, while a subtask is open", () => {
    const due = { ...task, due_date: "2026-12-10" };
    expect(daysLate(due, "2026-12-12")).toBe(2);
    expect(daysLate(due, "2026-12-10")).toBeNull();
    expect(daysLate(task, "2026-12-12")).toBeNull();
    expect(
      daysLate({ ...due, subtasks: [subtask("s1", "Taslak", true)] }, "2026-12-12"),
    ).toBeNull();
  });

  it("moves the due day to today, and a later start with it", () => {
    expect(moveToToday(task, "2026-12-12")).toEqual({ due_date: "2026-12-12" });
    expect(moveToToday({ ...task, start_date: "2026-12-20" }, "2026-12-12")).toEqual({
      due_date: "2026-12-12",
      start_date: "2026-12-12",
    });
    expect(moveToToday({ ...task, due_date: "2026-12-12" }, "2026-12-12")).toBeNull();
  });

  const items = { "GET /items/t1": () => json(200, item) };

  it("moves a task to the trash, closes and takes it back (V6, N4)", async () => {
    const server = fakeServer({
      ...routes,
      ...items,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "GET /access/items/t1/explanation": () =>
        json(200, { permissions: ["view", "edit", "delete"], reasons: [{ kind: "owner" }] }),
      "DELETE /items/t1": () => json(200, { ...item, deleted_at: at }),
      "POST /items/t1/restore": () => json(200, item),
    });
    await open(server, "/tasks/t1");
    await fireEvent.press(await screen.findByRole("button", { name: "Çöpe at" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Geri al" }));
    await waitFor(() => {
      expect(mutation(server).map((call) => call.path)).toEqual(["/items/t1", "/items/t1/restore"]);
    });
    expect(screen.queryByTestId("drawer-body")).toBeNull();
  });

  it("offers the trash only to who may delete (V6) and keeps unsaved text when the day moves", async () => {
    let current = task;
    const server = fakeServer({
      ...routes,
      ...items,
      "GET /tasks/t1": () => json(200, current),
      "GET /access/items/t1/explanation": () =>
        json(200, { permissions: ["view", "edit"], reasons: [{ kind: "assignee" }] }),
      "PATCH /tasks/t1": (call) => {
        current = { ...task, ...(call.body as Partial<Task>) };
        return json(200, current);
      },
    });
    await open(server, "/tasks/t1");
    await fireEvent.changeText(await screen.findByLabelText("Başlık"), "Yarım kalan");
    await fireEvent.press(await screen.findByRole("button", { name: "Bugüne taşı" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Bugüne taşı" })).toBeNull();
    });
    expect(screen.getByLabelText("Bitiş").props.value).not.toBe("");
    expect(screen.getByLabelText("Başlık").props.value).toBe("Yarım kalan");
    expect(screen.queryByRole("button", { name: "Çöpe at" })).toBeNull();
  });
});

describe("task model (G1, G2)", () => {
  it("shares calendar helpers", () => {
    expect(isDay("2026-02-29")).toBe(false);
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });

  it("checks the title and the dates", () => {
    expect(draftErrors(emptyDraft)).toEqual({ title: "required" });
    expect(
      draftErrors({ ...emptyDraft, title: "a", startDate: "x", dueDate: "2026-13-01" }),
    ).toEqual({ startDate: "invalidDay", dueDate: "invalidDay" });
    expect(
      draftErrors({ ...emptyDraft, title: "a", startDate: "2026-11-02", dueDate: "2026-11-01" }),
    ).toEqual({ dueDate: "dueBeforeStart" });
  });

  it("leaves empty fields and blank subtask rows out of a new task", () => {
    expect(createRequest({ ...emptyDraft, title: " Yaz " }, ["  ", "a"])).toEqual({
      title: "Yaz",
      subtasks: [{ title: "a" }],
    });
    expect(
      createRequest({ ...emptyDraft, title: "Yaz", dueDate: "2026-12-01" }, [" a ", "", "b"]),
    ).toEqual({ title: "Yaz", due_date: "2026-12-01", subtasks: [{ title: "a" }, { title: "b" }] });
  });

  it("patches only what changed and clears dates with null", () => {
    const same = draftOf(task);
    expect(itemPatch(task, same)).toBeNull();
    expect(datesPatch(task, same)).toBeNull();
    expect(itemPatch(task, { ...same, title: "Yeni" })).toEqual({ title: "Yeni" });
    expect(datesPatch(task, { ...same, startDate: "", dueDate: "2026-12-01" })).toEqual({
      start_date: null,
      due_date: "2026-12-01",
    });
  });
});

describe("tasks screen", () => {
  it("creates a task with subtasks and opens it", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "POST /tasks": () => json(201, task),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // The form starts with one subtask row.
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    // The summary shows every field, still editable (UX11).
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "01.12.2026");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    expect(mutation(server)[0]?.body).toEqual({
      title: "Raporu yaz",
      due_date: "2026-12-01",
      subtasks: [{ title: "Taslak" }],
    });
  });

  it("does not create a task without a subtask and says so beside the subtasks (G2, UX2)", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    const warning = "Görevi oluşturmak için en az bir alt adım ekle.";
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    expect(screen.queryByText(warning)).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("button", { name: "Alt adım 1 sil" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(await screen.findByText(warning)).toBeTruthy();
    expect(mutation(server)).toEqual([]);
    // The warning goes once a subtask is written.
    await fireEvent.press(screen.getByRole("button", { name: "Alt adım ekle" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await waitFor(() => {
      expect(screen.queryByText(warning)).toBeNull();
    });
  });

  it("goes to the next subtask line with Enter and adds one at the end (T7.8.14)", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    expect(screen.getByText("Gelen kutusuna eklenecek")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // An empty last line adds nothing.
    await fireEvent(screen.getByLabelText("Alt adım 1"), "submitEditing");
    expect(screen.queryByLabelText("Alt adım 2")).toBeNull();
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await fireEvent(screen.getByLabelText("Alt adım 1"), "submitEditing");
    expect(screen.getByLabelText("Alt adım 2")).toBeTruthy();
    // From a line in the middle it only moves on.
    await fireEvent(screen.getByLabelText("Alt adım 1"), "submitEditing");
    expect(screen.queryByLabelText("Alt adım 3")).toBeNull();
  });

  it("keeps the window open with an empty form to add another one (T7.8.14)", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "POST /tasks": () => json(201, task),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    await fireEvent.press(screen.getByRole("button", { name: "Bitiş: Bugün" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("checkbox", { name: "Bir tane daha ekle" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(screen.getByLabelText("Başlık").props.value).toBe("");
    });
    expect(screen.getByText(/^".*" oluşturuldu\.$/)).toBeTruthy();
    expect(screen.getByText("Adım 1 / 5")).toBeTruthy();
    expect(mutation(server)).toHaveLength(1);
  });

  it("keeps the form when creating fails", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "POST /tasks": () => apiError(500, "internal"),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Kalsın");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByText("Kaydedilemedi. Tekrar dene.")).toBeTruthy();
    expect(screen.getByLabelText("Başlık").props.value).toBe("Kalsın");
  });

  it("does not send a task without a title", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(await screen.findByText("Bu alan gerekli.")).toBeTruthy();
    expect(screen.getByText("Adım 1 / 5")).toBeTruthy();
    expect(mutation(server)).toEqual([]);
  });
});

describe("task detail (G1, G2)", () => {
  it("takes a checked subtask back from its notice (T7.8.17)", async () => {
    let first = subtask("s1", "Taslak");
    const server = fakeServer({
      ...routes,
      "GET /tasks/t1": () => json(200, { ...task, subtasks: [first] }),
      "POST /tasks/t1/subtasks/s1/complete": () => {
        first = subtask("s1", "Taslak", true);
        return json(200, first);
      },
      "POST /tasks/t1/subtasks/s1/reopen": () => {
        first = subtask("s1", "Taslak");
        return json(200, first);
      },
    });
    await open(server, "/tasks/t1");
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Taslak" }));
    expect(await screen.findByText('"Taslak" tamamlandı.')).toBeTruthy();
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Taslak" })).toBeChecked();
    });
    await fireEvent.press(screen.getByRole("button", { name: "Geri al" }));
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Taslak" })).not.toBeChecked();
    });
    // Opening it again is not something to take back.
    expect(screen.queryByRole("button", { name: "Geri al" })).toBeNull();
  });

  it("completes the whole task from the panel and takes it back (G3a)", async () => {
    let first = subtask("s1", "Taslak");
    const server = fakeServer({
      ...routes,
      "GET /items/t1": () => json(200, item),
      "GET /tasks/t1": () => json(200, { ...task, subtasks: [first] }),
      "POST /tasks/t1/subtasks/s1/complete": () => {
        first = subtask("s1", "Taslak", true);
        return json(200, first);
      },
      "POST /tasks/t1/subtasks/s1/reopen": () => {
        first = subtask("s1", "Taslak");
        return json(200, first);
      },
    });
    await open(server, "/tasks/t1");
    await fireEvent.press(await screen.findByRole("button", { name: "Tamamla" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Tamamla" })).toBeNull();
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Geri al" }));
    expect(await screen.findByRole("button", { name: "Tamamla" })).toBeTruthy();
  });

  it("checks and unchecks subtasks", async () => {
    const server = fakeServer({
      ...routes,
      "POST /tasks/t1/subtasks/s1/complete": () => json(200, subtask("s1", "Taslak", true)),
      "POST /tasks/t1/subtasks/s2/reopen": () => json(200, subtask("s2", "Gözden geçir")),
    });
    await open(server, "/tasks/t1");
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Taslak" }));
    await waitFor(() => {
      expect(mutation(server).map((call) => call.path)).toContain("/tasks/t1/subtasks/s1/complete");
    });
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Gözden geçir" })).toBeEnabled();
    });
    await fireEvent.press(screen.getByRole("checkbox", { name: "Gözden geçir" }));
    await waitFor(() => {
      expect(mutation(server).map((call) => call.path)).toContain("/tasks/t1/subtasks/s2/reopen");
    });
  });

  it("adds and renames a subtask", async () => {
    const server = fakeServer({
      ...routes,
      "POST /tasks/t1/subtasks": () => json(201, subtask("s3", "Yeni")),
      "PATCH /tasks/t1/subtasks/s1": () => json(200, subtask("s1", "Taslak 2")),
    });
    await open(server, "/tasks/t1");
    await fireEvent.changeText(await screen.findByLabelText("Yeni alt adım"), " Yeni ");
    await fireEvent.press(screen.getByRole("button", { name: "Alt adım ekle" }));
    await waitFor(() => {
      expect(mutation(server)[0]?.body).toEqual({ title: "Yeni" });
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Düzenle: Taslak" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım adı"), "Taslak 2");
    await fireEvent.press(saveButton("last"));
    await waitFor(() => {
      expect(mutation(server).some((call) => call.method === "PATCH")).toBe(true);
    });
  });

  it("keeps the last subtask and warns only when someone tries to delete it (G2, UX2)", async () => {
    const server = fakeServer({
      ...routes,
      "GET /tasks/t1": () => json(200, { ...task, subtasks: [subtask("s1", "Tek")] }),
    });
    await open(server, "/tasks/t1");
    const remove = await screen.findByRole("button", { name: "Sil: Tek" });
    expect(screen.queryByText("Görevde en az bir alt adım kalmalı.")).toBeNull();
    await fireEvent.press(remove);
    expect(await screen.findByText("Görevde en az bir alt adım kalmalı.")).toBeTruthy();
    expect(mutation(server).some((call) => call.method === "DELETE")).toBe(false);
  });

  it("saves only the changed fields and clears a date", async () => {
    const server = fakeServer({
      ...routes,
      "PATCH /items/t1": () => json(200, { ...item, title: "Yeni başlık" }),
      "PATCH /tasks/t1": () => json(200, task),
    });
    await open(server, "/tasks/t1");
    await fireEvent.changeText(await screen.findByLabelText("Başlık"), "Yeni başlık");
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "");
    await fireEvent.press(saveButton("first"));
    await waitFor(() => {
      expect(mutation(server)).toHaveLength(2);
    });
    expect(mutation(server)[0]?.body).toEqual({ title: "Yeni başlık" });
    expect(mutation(server)[1]?.body).toEqual({ start_date: null });
  });

  it("keeps the edits when saving fails", async () => {
    await open(
      fakeServer({ ...routes, "PATCH /items/t1": () => apiError(500, "internal") }),
      "/tasks/t1",
    );
    await fireEvent.changeText(await screen.findByLabelText("Başlık"), "Kaybolmasın");
    await fireEvent.press(saveButton("first"));
    expect(await screen.findByText("Kaydedilemedi. Tekrar dene.")).toBeTruthy();
    expect(screen.getByLabelText("Başlık").props.value).toBe("Kaybolmasın");
  });

  it("explains a refused check (G4)", async () => {
    await open(
      fakeServer({
        ...routes,
        "POST /tasks/t1/subtasks/s1/complete": () => apiError(403, "forbidden"),
      }),
      "/tasks/t1",
    );
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Taslak" }));
    expect(await screen.findByText("Bunu yapma yetkin yok.")).toBeTruthy();
  });

  it("opens the tag picker", async () => {
    await open(fakeServer({ ...routes, "GET /tags": () => json(200, []) }), "/tasks/t1");
    await fireEvent.press(await screen.findByRole("button", { name: "Etiketleri düzenle" }));
    expect(await screen.findByLabelText("Yeni etiket")).toBeTruthy();
  });

  it("looks the same for a hidden and a missing task (V9)", async () => {
    await open(fakeServer({ "GET /me": () => json(200, user) }), "/tasks/t1");
    expect(await screen.findByText(i18n.t("items.detail.notFound"))).toBeTruthy();
  });
});

describe("tags while creating (E8, T7.5.2)", () => {
  const work = { id: "g1", name: "İş", team_id: null, color: null, created_at: at, updated_at: at };

  it("attaches the chosen tags once the task exists", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "GET /tags": () => json(200, [work]),
      "POST /tasks": () => json(201, task),
      "PUT /items/t1/tags/g1": () => json(204, null),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    // The filter bar shows the tag too; the form's chip comes last.
    await fireEvent.press((await screen.findAllByText("İş")).at(-1)!);
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    expect(mutation(server).map((call) => `${call.method} ${call.path}`)).toEqual([
      "POST /tasks",
      "PUT /items/t1/tags/g1",
    ]);
  });

  it("keeps the new task and warns when a tag cannot be attached", async () => {
    const server = fakeServer({
      ...routes,
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "GET /tags": () => json(200, [work]),
      "POST /tasks": () => json(201, task),
      "PUT /items/t1/tags/g1": () => apiError(500, "internal"),
    });
    await open(server, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    // The filter bar shows the tag too; the form's chip comes last.
    await fireEvent.press((await screen.findAllByText("İş")).at(-1)!);
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByText("Kaydedildi, ama bazı etiketler takılamadı.")).toBeTruthy();
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
  });
});
