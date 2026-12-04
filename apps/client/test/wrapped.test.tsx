import { ApiProvider } from "@secondbrain/api-client/react";
import type { Wrapped, WrappedPeriod } from "@secondbrain/api-types";
import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react-native";

import { WrappedCards } from "@/features/wrapped";
import { wrappedCard, wrappedLines } from "@/features/wrapped/model";
import { i18n } from "@/lib/i18n";
import type { ShareCard } from "@/lib/share-image";

import { fakeServer, json } from "./support/api";

const mine = "r-mine";
const shared = "r-shared";

const wrapped = (period: WrappedPeriod, over: Partial<Wrapped> = {}): Wrapped => ({
  period,
  start: "2026-11-01",
  end: "2026-11-30",
  tasks_completed: 12,
  routine_days_done: 40,
  routine_days_scheduled: 50,
  longest_streak: 9,
  longest_streak_routine: mine,
  summary: {
    week_start: "2026-11-01",
    week_end: "2026-11-30",
    routines: [
      { routine_id: shared, title: "Ortak koşu", done_days: 25, scheduled_days: 30, streak: 2 },
      { routine_id: mine, title: "Su iç", done_days: 15, scheduled_days: 20, streak: 9 },
    ],
    goals: [
      { goal_id: "g-shared", title: "Takım hedefi", actual_percent: 60, expected_percent: 50 },
    ],
    sessions: [
      { item_id: "t-shared", title: "Ortak proje", minutes: 300 },
      { item_id: null, title: "Genel", minutes: 95 },
    ],
    work_minutes: 395,
    forgotten: [],
  },
  own: [mine],
  empty: false,
  ...over,
});

const t = i18n.t.bind(i18n);

// T7.3.1: Wrapped cards and the image made on the device.
describe("Wrapped model", () => {
  it("lists every title in the app but only own titles on the image (OZ4)", () => {
    const w = wrapped("month");
    expect(wrappedLines(w, t, false)).toEqual([
      "Öne çıkan rutin: Ortak koşu",
      "En çok çalıştığın: Ortak proje · 5 sa",
      "Takım hedefi: %60",
    ]);
    const card = wrappedCard(w, t, "tr", "Routune");
    expect(card.lines).toEqual(["Öne çıkan rutin: Su iç", "En çok çalıştığın: Genel · 1 sa 35 dk"]);
    const text = JSON.stringify(card);
    for (const other of ["Ortak koşu", "Ortak proje", "Takım hedefi"]) {
      expect(text).not.toContain(other);
    }
    expect(card.title).toBe("Kasım ayım");
    expect(card.stats.map((s) => s.value)).toEqual(["12", "40/50", "9 gün", "6 sa 35 dk"]);
  });
});

describe("WrappedCards", () => {
  async function setup(byPeriod: Record<WrappedPeriod, Wrapped>) {
    const server = fakeServer({
      "GET /wrapped": (call) => {
        const period = new URL(`http://x${call.path}`).searchParams.get("period") as WrappedPeriod;
        return json(200, byPeriod[period]);
      },
    });
    const shared: ShareCard[] = [];
    const share = (card: ShareCard) => {
      shared.push(card);
      return Promise.resolve("downloaded" as const);
    };
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    await render(
      <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
        <WrappedCards share={share} />
      </ApiProvider>,
    );
    return { shared };
  }

  it("shows the finished periods with something to tell and shares the image (OZ2, OZ5)", async () => {
    const { shared } = await setup({
      week: wrapped("week", { start: "2026-11-23", end: "2026-11-29" }),
      month: wrapped("month"),
      year: wrapped("year", { empty: true, start: "2025-01-01", end: "2025-12-31" }),
    });
    expect(await screen.findByText("Geçen haftan")).toBeTruthy();
    expect(screen.getByText("Kasım ayın")).toBeTruthy();
    expect(screen.queryByTestId("wrapped-year")).toBeNull();
    expect(screen.getAllByText("Tamamlanan görev")).toHaveLength(2);
    await fireEvent.press(screen.getAllByRole("button", { name: "Görsel olarak paylaş" })[1]!);
    await waitFor(() => {
      expect(shared).toHaveLength(1);
    });
    expect(shared[0]?.title).toBe("Kasım ayım");
    expect(await screen.findByText("Görsel hazır.")).toBeTruthy();
  });
});
