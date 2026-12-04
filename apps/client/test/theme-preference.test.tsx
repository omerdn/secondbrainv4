import { ThemeScope, themeVars } from "@secondbrain/ui";
import { render, screen as rtl } from "@testing-library/react-native";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";
import { Text } from "react-native";

import { AppTheme } from "@/features/appearance";

import { fakeServer, json, memoryTokenStore, user } from "./support/api";
import { renderApp } from "./support/router";

// The device store (secure-store under Jest's iOS resolution), kept in memory per test.
const mockStored = new Map<string, string>();
jest.mock("expo-secure-store", () => ({
  getItemAsync: (key: string) => Promise.resolve(mockStored.get(key) ?? null),
  setItemAsync: (key: string, value: string) => {
    mockStored.set(key, value);
    return Promise.resolve();
  },
}));

// The operating system's scheme, and `vars()` passed through so the applied variables are
// visible in props (see theme.test.tsx).
let mockSystemScheme: "light" | "dark" = "light";
jest.mock("nativewind", () => ({
  ...jest.requireActual<object>("nativewind"),
  vars: (v: Record<string, string>) => v,
  useColorScheme: () => ({ colorScheme: mockSystemScheme }),
}));

const background = (scheme: "light" | "dark") =>
  themeVars({ scheme })["--color-background"] ?? "missing";

/** The `--color-background` a themed element applies. */
function appliedBackground(style: unknown): unknown {
  const list = (Array.isArray(style) ? style.flat(Infinity) : [style]) as unknown[];
  const merged = Object.assign(
    {},
    ...list.filter((s) => typeof s === "object" && s !== null),
  ) as Record<string, unknown>;
  return merged["--color-background"];
}

/** Which scheme the root theme applies. */
function appliedScheme(): "light" | "dark" | "neither" {
  const value = appliedBackground(screen.getByTestId("theme-root").props.style);
  if (value === background("dark")) return "dark";
  return value === background("light") ? "light" : "neither";
}

const openSettings = () =>
  renderApp(fakeServer({ "GET /me": () => json(200, user) }).api, "/settings", {
    tokenStore: memoryTokenStore("t"),
  });

const option = (name: string) => screen.getByRole("radio", { name });

beforeEach(() => {
  mockStored.clear();
  mockSystemScheme = "light";
});

describe("theme choice (UX8)", () => {
  it("defaults to System and follows the operating system", async () => {
    mockSystemScheme = "dark";
    await openSettings();
    expect(await screen.findByText("Tema")).toBeOnTheScreen();
    expect(option("Sistem").props.accessibilityState).toMatchObject({ checked: true });
    expect(appliedScheme()).toBe("dark");
  });

  it("applies the chosen theme over the system one and remembers it", async () => {
    mockSystemScheme = "dark";
    await openSettings();
    await screen.findByText("Tema");
    await fireEvent.press(option("Açık"));
    expect(option("Açık").props.accessibilityState).toMatchObject({ checked: true });
    expect(appliedScheme()).toBe("light");
    expect(mockStored.get("pref.theme")).toBe("light");

    await fireEvent.press(option("Koyu"));
    expect(appliedScheme()).toBe("dark");
    expect(mockStored.get("pref.theme")).toBe("dark");

    await fireEvent.press(option("Sistem"));
    expect(appliedScheme()).toBe("dark");
    expect(mockStored.get("pref.theme")).toBe("system");
  });

  it("restores the choice when the app opens again", async () => {
    mockStored.set("pref.theme", "dark");
    await openSettings();
    await screen.findByText("Tema");
    await waitFor(() => {
      expect(option("Koyu").props.accessibilityState).toMatchObject({ checked: true });
    });
    expect(appliedScheme()).toBe("dark");
  });

  it("reads an unknown stored value as System", async () => {
    mockStored.set("pref.theme", "sepia");
    await openSettings();
    await screen.findByText("Tema");
    await act(async () => {
      await Promise.resolve();
    });
    expect(option("Sistem").props.accessibilityState).toMatchObject({ checked: true });
    expect(appliedScheme()).toBe("light");
  });

  it("gives modals (ThemeScope) the chosen theme", async () => {
    mockStored.set("pref.theme", "dark");
    await render(
      <AppTheme>
        <ThemeScope>
          <Text>modal</Text>
        </ThemeScope>
      </AppTheme>,
    );
    await waitFor(() => {
      expect(appliedBackground(rtl.getByTestId("theme-scope").props.style)).toBe(
        background("dark"),
      );
    });
  });
});
