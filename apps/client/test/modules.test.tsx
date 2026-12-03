import type { Item, ModuleState, Team, TeamDetail, Today } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { i18n } from "@/lib/i18n";
import { ModuleRoute, moduleKeyOf, registerModule } from "@/lib/modules";

import {
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-12-03T09:00:00Z";

const budgetItem: Item = {
  id: "b1",
  kind: "module:budget-category",
  title: "Market",
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: at,
  team_visibility: null,
  deleted_at: null,
};

const emptyToday: Today = {
  today: "2026-12-03",
  routines: [],
  overdue: [],
  upcoming: [],
  goals: [],
  forgotten: [],
  forgotten_days: 7,
  resume: [],
  session: null,
};

const team: Team = {
  id: "t1",
  name: "Ekip",
  color: "#16a34a",
  logo_url: null,
  created_at: at,
  role: "admin",
};

const detail = (role: Team["role"]): TeamDetail => ({
  team: { ...team, role },
  members: [{ user_id: "u1", display_name: "Ali", role, active: true }],
});

const state = (enabled: boolean, available = enabled): ModuleState => ({
  key: "budget",
  enabled,
  available,
});

/** A stand-in module, registered the way `features/modules` registers real ones (M1). */
const budget = {
  key: "budget",
  label: () => "Bütçe",
  href: "/budget",
  icon: "wallet-outline" as const,
  HomeWidget: () => <Text>Bu ay 1.200 ₺ harcadın</Text>,
  CardBody: ({ item }: { item: Item }) => <Text>{`${item.title}: 300 ₺`}</Text>,
};

function BudgetScreen() {
  return (
    <ModuleRoute moduleKey="budget">
      <Text>Bütçe ekranı</Text>
    </ModuleRoute>
  );
}

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

/** A server whose module switch flips with each PUT. */
function server(initial: ModuleState, role: Team["role"] = "admin") {
  let current = initial;
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, [current]),
    "PUT /modules/budget": (call) => {
      const enabled = (call.body as { enabled: boolean }).enabled;
      current = state(enabled);
      return json(200, current);
    },
    "GET /today": () => json(200, emptyToday),
    "GET /items": () => json(200, [budgetItem]),
    "GET /teams": () => json(200, [{ ...team, role }]),
    "GET /team-invitations": () => json(200, []),
    "GET /teams/t1": () => json(200, detail(role)),
    "GET /teams/t1/matrix": () => json(200, { roles: [] }),
    "GET /tags": () => json(200, []),
    "GET /notebooks": () => json(200, []),
    "GET /teams/t1/modules": () => json(200, [state(false)]),
    "PUT /teams/t1/modules/budget": () => json(200, state(true)),
  });
}

const open = (s: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(s.api, url, {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/budget": BudgetScreen },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("module kinds (M1)", () => {
  it("belong to the module named before the dash", () => {
    expect(moduleKeyOf("module:budget")).toBe("budget");
    expect(moduleKeyOf("module:budget-category")).toBe("budget");
    expect(moduleKeyOf("task")).toBeNull();
  });
});

describe("without registered modules", () => {
  it("asks nothing and shows no module settings", async () => {
    const s = server(state(true));
    await open(s, "/settings");
    expect(await screen.findByText("Dil")).toBeTruthy();
    expect(screen.queryByText("Modüller")).toBeNull();
    expect(s.calls.some((call) => call.path === "/modules")).toBe(false);
  });
});

describe("a registered module (M1, T6.1.2)", () => {
  let unregister: () => void = () => undefined;
  beforeEach(() => {
    unregister = registerModule(budget);
  });
  afterEach(() => {
    unregister();
  });

  it("refuses to be registered twice", () => {
    expect(() => registerModule(budget)).toThrow('module "budget" is registered twice');
  });

  it("is turned on in settings and then shows up in the menu", async () => {
    const s = server(state(false));
    await open(s, "/settings");
    expect(await screen.findByText("Modüller")).toBeTruthy();
    expect(screen.getByText("Kapalı")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Bütçe modülünü aç" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PUT /modules/budget"]);
    });
    expect(s.calls.find((call) => call.method === "PUT")?.body).toEqual({ enabled: true });
    expect(await screen.findByText("Açık")).toBeTruthy();

    await open(s, "/more");
    expect(await screen.findByRole("link", { name: "Bütçe" })).toBeTruthy();
  });

  it("stays out of the menu, home and item cards while off", async () => {
    const s = server(state(false));
    await open(s, "/more");
    expect(await screen.findByRole("link", { name: "Etiketler" })).toBeTruthy();
    expect(screen.queryByRole("link", { name: "Bütçe" })).toBeNull();

    await open(s, "/");
    expect(await screen.findByText("Rutinler")).toBeTruthy();
    expect(screen.queryByText("Bu ay 1.200 ₺ harcadın")).toBeNull();
  });

  it("adds its home widget and its part of the item card while available", async () => {
    const s = server(state(true));
    await open(s, "/");
    expect(await screen.findByText("Bu ay 1.200 ₺ harcadın")).toBeTruthy();

    await open(s, "/archive");
    expect(await screen.findByText("Market: 300 ₺")).toBeTruthy();
  });

  it("shows its screen only while available", async () => {
    await open(server(state(false)), "/budget");
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(screen.queryByText("Bütçe ekranı")).toBeNull();

    await open(server(state(false, true)), "/budget");
    expect(await screen.findByText("Bütçe ekranı")).toBeTruthy();
  });

  it("is marked as on through the team when a team turned it on", async () => {
    await open(server(state(false, true)), "/settings");
    expect(await screen.findByText("Takımın üzerinden açık")).toBeTruthy();
    expect(screen.getByText("Kapalı")).toBeTruthy();
  });

  it("is switched for a team by its admin", async () => {
    const s = server(state(false));
    await open(s, "/teams/t1");
    await fireEvent.press(await screen.findByRole("button", { name: "Bütçe modülünü aç" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PUT /teams/t1/modules/budget"]);
    });
  });

  it("is only read by a team's managers", async () => {
    const s = server(state(false), "manager");
    await open(s, "/teams/t1");
    expect(await screen.findByText("Modüller")).toBeTruthy();
    expect(screen.getByText("Kapalı")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Bütçe modülünü aç" })).toBeNull();
    expect(writes(s.calls)).toEqual([]);
  });
});
