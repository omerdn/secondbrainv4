import type { Subtask, Task } from "@secondbrain/api-types";
import { Button, ToastProvider } from "@secondbrain/ui";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react-native";
import { SafeAreaProvider } from "react-native-safe-area-context";

import { useCompleteTask } from "@/lib/complete-task";
import { i18n } from "@/lib/i18n";

import { apiError, fakeServer, json, Providers } from "./support/api";

const at = "2026-12-12T09:00:00Z";
const subtask = (id: string, done = false): Subtask => ({
  id,
  task_id: "t1",
  title: id,
  position: 0,
  done_at: done ? at : null,
  done_by: done ? "u1" : null,
  assignee_ids: [],
});
const task = (subtasks: Subtask[]): Task => ({
  item: {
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
  },
  start_date: null,
  due_date: null,
  subtasks,
  tags: [],
  pages: [],
  member_ids: ["u1"],
});

function Probe() {
  const { complete } = useCompleteTask();
  return (
    <Button
      title="Bitir"
      onPress={() => {
        complete("t1");
      }}
    />
  );
}

const open = (server: ReturnType<typeof fakeServer>) =>
  render(
    <Providers api={server.api} transport="bearer">
      <SafeAreaProvider
        initialMetrics={{
          frame: { x: 0, y: 0, width: 1280, height: 860 },
          insets: { top: 0, right: 0, bottom: 0, left: 0 },
        }}
      >
        <ToastProvider>
          <Probe />
        </ToastProvider>
      </SafeAreaProvider>
    </Providers>,
  );
const posts = (server: ReturnType<typeof fakeServer>) =>
  server.calls.filter((call) => call.method === "POST").map((call) => call.path);

beforeEach(async () => {
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("completing a whole task (G3a)", () => {
  it("completes only the open subtasks, and undo reopens only those", async () => {
    const server = fakeServer({
      "GET /tasks/t1": () => json(200, task([subtask("s1", true), subtask("s2"), subtask("s3")])),
      "POST /tasks/t1/subtasks/s2/complete": () => json(200, subtask("s2", true)),
      "POST /tasks/t1/subtasks/s3/complete": () => json(200, subtask("s3", true)),
      "POST /tasks/t1/subtasks/s2/reopen": () => json(200, subtask("s2")),
      "POST /tasks/t1/subtasks/s3/reopen": () => json(200, subtask("s3")),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Bitir" }));
    expect(await screen.findByText('"Raporu yaz" tamamlandı.')).toBeTruthy();
    expect(posts(server)).toEqual([
      "/tasks/t1/subtasks/s2/complete",
      "/tasks/t1/subtasks/s3/complete",
    ]);
    await fireEvent.press(screen.getByRole("button", { name: "Geri al" }));
    await waitFor(() => {
      expect(posts(server).slice(2)).toEqual([
        "/tasks/t1/subtasks/s2/reopen",
        "/tasks/t1/subtasks/s3/reopen",
      ]);
    });
  });

  it("changes nothing on a finished task", async () => {
    const server = fakeServer({ "GET /tasks/t1": () => json(200, task([subtask("s1", true)])) });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Bitir" }));
    expect(await screen.findByText('"Raporu yaz" zaten tamamlanmış.')).toBeTruthy();
    expect(posts(server)).toEqual([]);
    expect(screen.queryByRole("button", { name: "Geri al" })).toBeNull();
  });

  it("says when the server refuses", async () => {
    const server = fakeServer({
      "GET /tasks/t1": () => json(200, task([subtask("s1")])),
      "POST /tasks/t1/subtasks/s1/complete": () => apiError(403, "forbidden"),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Bitir" }));
    expect(await screen.findByText("Bunu yapma yetkin yok.")).toBeTruthy();
  });
});
