import { existsSync } from "node:fs";
import { join } from "node:path";

import { render } from "@testing-library/react-native";
import { act, fireEvent, screen, within } from "expo-router/testing-library";
import { useWindowDimensions } from "react-native";

import {
  activeTab,
  destinations,
  isActive,
  moreItems,
  PlaceholderScreen,
  settings,
  sidebarDestinations,
  tabs,
  topBarDestinations,
} from "@/features/shell";
import { i18n } from "@/lib/i18n";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

beforeEach(() => {
  resetCredentials();
  setWidth(390);
});

const signedIn = (url: string) =>
  renderApp(fakeServer({ "GET /me": () => json(200, user) }).api, url, {
    tokenStore: memoryTokenStore("t"),
  });

const header = (name: string) => screen.findByRole("header", { name });

describe("navigation model", () => {
  it("matches routes by prefix, with / matching only itself", () => {
    expect(isActive("/", "/")).toBe(true);
    expect(isActive("/tasks", "/")).toBe(false);
    expect(isActive("/tasks/42", "/tasks")).toBe(true);
    expect(isActive("/tasksx", "/tasks")).toBe(false);
  });

  it("has at most five bottom tabs, the rest under More", () => {
    expect(tabs.length).toBeLessThanOrEqual(5);
    expect(tabs.at(-1)?.key).toBe("more");
    const tabbed = new Set(tabs.map((t) => t.key));
    for (const d of destinations) {
      expect(tabbed.has(d.key) !== moreItems.some((m) => m.key === d.key)).toBe(true);
    }
    expect(moreItems.at(-1)).toBe(settings);
  });

  it("highlights More for destinations without a tab", () => {
    expect(activeTab("/")).toBe("today");
    expect(activeTab("/tasks/1")).toBe("tasks");
    expect(activeTab("/goals")).toBe("more");
    expect(activeTab("/settings")).toBe("more");
    expect(activeTab("/more")).toBe("more");
    expect(activeTab("/elsewhere")).toBeNull();
  });

  it("has a route file for every destination", () => {
    for (const d of [...destinations, settings]) {
      const file = d.href === "/" ? "index" : d.href.slice(1);
      const dir = join(__dirname, "..", "app", "(app)");
      // `section.tsx`, or `section/index.tsx` for a section with routes under it.
      const found =
        existsSync(join(dir, `${file}.tsx`)) || existsSync(join(dir, file, "index.tsx"));
      expect(found).toBe(true);
    }
  });
});

describe("phone layout (< md)", () => {
  it("shows bottom tabs and no sidebar", async () => {
    await signedIn("/");
    await header("Bugün");
    expect(screen.getByTestId("tab-bar")).toBeOnTheScreen();
    expect(screen.getAllByRole("tab")).toHaveLength(tabs.length);
    expect(screen.queryByTestId("sidebar")).toBeNull();
    expect(screen.getByRole("tab", { name: "Bugün" })).toBeSelected();
    // The top row: search, notifications and the account menu; calendar and friends stay in More.
    expect(screen.getByRole("button", { name: "Ara" })).toBeOnTheScreen();
    expect(screen.getByRole("button", { name: "Bildirimler" })).toBeOnTheScreen();
    expect(screen.getByRole("button", { name: "Hesap menüsü, Ali" })).toBeOnTheScreen();
    expect(screen.queryByRole("button", { name: "Takvim" })).toBeNull();
  });

  it("switches sections from the tab bar", async () => {
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("tab", { name: "Görevler" })));
    expect(await header("Görevler")).toBeOnTheScreen();
    expect(screen).toHavePathname("/tasks");
    expect(screen.getByRole("tab", { name: "Görevler" })).toBeSelected();
  });

  it("reaches the other sections through the More drawer (UX6)", async () => {
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("tab", { name: "Daha fazla" })));
    const drawer = screen.getByTestId("nav-drawer");
    expect(within(drawer).getByRole("header", { name: "Odak" })).toBeOnTheScreen();
    await act(() => fireEvent.press(within(drawer).getByRole("link", { name: "Hedefler" })));
    expect(await header("Hedefler")).toBeOnTheScreen();
    expect(screen.queryByTestId("nav-drawer")).toBeNull();
    expect(screen.getByRole("tab", { name: "Daha fazla" })).toBeSelected();
  });

  it("has the round add button between the tabs (UX6)", async () => {
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Yeni ekle" })));
    for (const kind of ["Görev", "Rutin", "Hedef"]) {
      expect(screen.getByRole("menuitem", { name: kind })).toBeOnTheScreen();
    }
  });
});

describe("wide layout (≥ md)", () => {
  it("shows the modules in the sidebar and the rest in the top bar (UX4, T7.6.8)", async () => {
    setWidth(1280);
    await signedIn("/");
    await header("Bugün");
    expect(screen.getByTestId("sidebar")).toBeOnTheScreen();
    expect(screen.getByTestId("top-bar")).toBeOnTheScreen();
    expect(screen.queryByTestId("tab-bar")).toBeNull();
    for (const d of sidebarDestinations) {
      expect(screen.getByRole("link", { name: i18n.t(`nav.${d.key}`) })).toBeOnTheScreen();
    }
    // Calendar, friends, notifications and settings left the sidebar for the top bar.
    for (const key of [...topBarDestinations.map((d) => d.key), "settings"] as const) {
      expect(screen.queryByRole("link", { name: i18n.t(`nav.${key}`) })).toBeNull();
    }
    for (const d of topBarDestinations) {
      expect(screen.getByRole("button", { name: i18n.t(`nav.${d.key}`) })).toBeOnTheScreen();
    }
    expect(screen.getByRole("button", { name: "Ara" })).toBeOnTheScreen();
    expect(screen.getByRole("button", { name: "Hesap menüsü, Ali" })).toBeOnTheScreen();
    expect(screen.getByRole("link", { name: "Bugün" })).toBeSelected();
  });

  it("opens settings and notification preferences from the account menu", async () => {
    setWidth(1280);
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Hesap menüsü, Ali" })));
    expect(screen.getByText(user.email)).toBeOnTheScreen();
    await act(() => fireEvent.press(screen.getByRole("menuitem", { name: "Bildirim tercihleri" })));
    expect(screen).toHavePathname("/notifications/preferences");
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Hesap menüsü, Ali" })));
    await act(() => fireEvent.press(screen.getByRole("menuitem", { name: "Ayarlar" })));
    expect(await header("Ayarlar")).toBeOnTheScreen();
  });

  it("signs out from the account menu only after confirming", async () => {
    setWidth(1280);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "POST /auth/logout": () => json(204),
    });
    await renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Hesap menüsü, Ali" })));
    await act(() => fireEvent.press(screen.getByRole("menuitem", { name: "Çıkış yap" })));
    expect(screen.getByText("Çıkış yapılsın mı?")).toBeOnTheScreen();
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Vazgeç" })));
    expect(screen.queryByText("Çıkış yapılsın mı?")).toBeNull();
    expect(screen).toHavePathname("/");
    await act(() => fireEvent.press(screen.getByRole("menuitem", { name: "Çıkış yap" })));
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Çıkış yap" })));
    expect(await screen.findByRole("button", { name: i18n.t("auth.login.submit") })).toBeTruthy();
  });

  it("goes to calendar from the top bar", async () => {
    setWidth(800);
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Takvim" })));
    expect(await header("Takvim")).toBeOnTheScreen();
    expect(screen.getByRole("button", { name: "Takvim" })).toBeSelected();
    expect(screen.getByRole("link", { name: "Bugün" })).not.toBeSelected();
  });

  it("describes what each placeholder section will hold (T0.7.5)", async () => {
    // Every section has its screen now; the placeholder stays for modules to come.
    const placeholder = await render(<PlaceholderScreen section="calendar" />);
    expect(placeholder.getByText(i18n.t("common.comingSoon.title"))).toBeOnTheScreen();
    expect(placeholder.getByText(i18n.t("common.comingSoon.sections.calendar"))).toBeOnTheScreen();
  });

  it("keeps the sign-out action in the account card of the settings", async () => {
    setWidth(1280);
    await signedIn("/settings");
    await header("Ayarlar");
    expect(screen.getByText(i18n.t("settings.account"))).toBeOnTheScreen();
    expect(screen.getByRole("button", { name: i18n.t("auth.session.signOut") })).toBeOnTheScreen();
  });

  it("groups the sidebar into Odak, Takip and Düzen, archive and trash below (UX6)", async () => {
    setWidth(1280);
    await signedIn("/");
    await header("Bugün");
    const group = (key: string) => screen.getByTestId(`nav-group-${key}`);
    expect(within(group("focus")).getByRole("header", { name: "Odak" })).toBeOnTheScreen();
    for (const name of ["Bugün", "Görevler", "Rutinler", "Hedefler"]) {
      expect(within(group("focus")).getByRole("link", { name })).toBeOnTheScreen();
    }
    for (const name of ["Takipler", "Çalışma oturumu", "Defterler"]) {
      expect(within(group("track")).getByRole("link", { name })).toBeOnTheScreen();
    }
    for (const name of ["Takımlar", "Arkadaşlar", "Şablonlar", "Etiketler", "Görünümler"]) {
      expect(within(group("organize")).getByRole("link", { name })).toBeOnTheScreen();
    }
    for (const name of ["Arşiv", "Çöp kutusu"]) {
      expect(screen.getByRole("link", { name })).toBeOnTheScreen();
      expect(within(group("organize")).queryByRole("link", { name })).toBeNull();
    }
  });

  it("opens a creation window from Yeni ekle (UX6)", async () => {
    setWidth(1280);
    await signedIn("/");
    await header("Bugün");
    expect(screen.queryByText(i18n.t("tasks.new"))).toBeNull();
    await act(() => fireEvent.press(screen.getByRole("button", { name: "Yeni ekle" })));
    await act(() => fireEvent.press(screen.getByRole("menuitem", { name: "Görev" })));
    expect((await screen.findAllByText(i18n.t("tasks.new"))).length).toBeGreaterThan(0);
  });

  it("navigates from the sidebar", async () => {
    setWidth(800);
    await signedIn("/");
    await header("Bugün");
    await act(() => fireEvent.press(screen.getByRole("link", { name: "Takipler" })));
    expect(await header("Takipler")).toBeOnTheScreen();
    expect(screen.getByRole("link", { name: "Takipler" })).toBeSelected();
  });
});
