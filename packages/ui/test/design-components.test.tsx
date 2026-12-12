import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react-native";
import { SafeAreaProvider } from "react-native-safe-area-context";

import {
  Badge,
  buttonLook,
  Checkbox,
  ConfirmDialog,
  DEFAULT_TOAST_DURATION,
  Dialog,
  Drawer,
  FilterPill,
  Menu,
  placeBelow,
  SegmentedControl,
  Select,
  Switch,
  TOOLTIP_DELAY_MS,
  themes,
  ToastProvider,
  useHoverIntent,
  useMenu,
  useToast,
} from "../src";

const day = themes.light;
const rest = { pressed: false, hovered: false, disabled: false };

describe("buttonLook (T7.8.3, EtkilesimDurumlari)", () => {
  const fx = "0 4px 12px rgba(47, 107, 79, .25)";

  it("draws the primary button in every state of the sheet", () => {
    expect(buttonLook("primary", day, rest, fx)).toEqual({ bg: "#2F6B4F", fg: "#FFFFFF" });
    expect(buttonLook("primary", day, { ...rest, hovered: true }, fx)).toEqual({
      bg: "#265A42",
      fg: "#FFFFFF",
      shadow: fx,
    });
    expect(buttonLook("primary", day, { ...rest, pressed: true }, fx)).toEqual({
      bg: "#1F4B37",
      fg: "#FFFFFF",
      scale: 0.97,
    });
    expect(buttonLook("primary", day, { ...rest, disabled: true }, fx)).toEqual({
      bg: "#D7E3DC",
      fg: "#5E7A6B",
    });
  });

  it("draws secondary, quiet, soft and the quiet danger button as the sheet does", () => {
    expect(buttonLook("secondary", day, rest, fx)).toEqual({
      bg: "#FFFFFF",
      fg: "#1E1B17",
      border: "#E6DFD3",
    });
    expect(buttonLook("secondary", day, { ...rest, disabled: true }, fx)).toEqual({
      bg: "#F7F4EE",
      fg: "#8A8174",
      border: "#EDE7DC",
    });
    expect(buttonLook("quiet", day, rest, fx)).toEqual({ bg: "transparent", fg: "#5E574D" });
    expect(buttonLook("quiet", day, { ...rest, hovered: true }, fx).bg).toBe("#F1ECE3");
    expect(buttonLook("soft", day, { ...rest, pressed: true }, fx)).toEqual({
      bg: "#C2DCCB",
      fg: "#183D2C",
      scale: 0.94,
    });
    expect(buttonLook("dangerQuiet", day, { ...rest, pressed: true }, fx)).toEqual({
      bg: "#F4D6CD",
      fg: "#7E2B1C",
      scale: 0.97,
    });
    expect(buttonLook("dangerQuiet", day, { ...rest, disabled: true }, fx).fg).toBe("#C79D93");
  });

  it("keeps the label readable in the evening theme too", () => {
    const evening = themes.dark;
    const look = buttonLook("primary", evening, rest, fx);
    expect(look).toEqual({ bg: evening.primary, fg: evening["on-primary"] });
  });
});

describe("selection controls", () => {
  it("Checkbox reports its state and toggles; mixed becomes checked", async () => {
    const onChange = jest.fn();
    const { rerender } = await render(
      <Checkbox checked={false} onChange={onChange} label="Bugün" />,
    );
    await fireEvent.press(screen.getByRole("checkbox", { name: "Bugün" }));
    expect(onChange).toHaveBeenLastCalledWith(true);
    await rerender(<Checkbox checked="mixed" onChange={onChange} label="Bugün" />);
    expect(screen.getByTestId("checkbox-mixed")).toBeTruthy();
    await fireEvent.press(screen.getByRole("checkbox", { name: "Bugün" }));
    expect(onChange).toHaveBeenLastCalledWith(true);
  });

  it("Switch is a switch and flips", async () => {
    const onChange = jest.fn();
    await render(<Switch value onChange={onChange} label="Zil" />);
    const control = screen.getByRole("switch", { name: "Zil" });
    expect(control.props.accessibilityState).toMatchObject({ checked: true });
    await fireEvent.press(control);
    expect(onChange).toHaveBeenCalledWith(false);
  });

  it("SegmentedControl marks the chosen segment and changes it", async () => {
    const onChange = jest.fn();
    await render(
      <SegmentedControl
        label="Görünüm"
        value="pano"
        onChange={onChange}
        segments={[
          { value: "pano", label: "Pano" },
          { value: "takvim", label: "Takvim" },
        ]}
      />,
    );
    expect(screen.getByRole("radio", { name: "Pano" }).props.accessibilityState).toMatchObject({
      selected: true,
    });
    await fireEvent.press(screen.getByRole("radio", { name: "Takvim" }));
    expect(onChange).toHaveBeenCalledWith("takvim");
  });

  it("FilterPill tells whether it is selected", async () => {
    const onPress = jest.fn();
    await render(<FilterPill label="Bu hafta" selected onPress={onPress} count={2} />);
    const pill = screen.getByRole("button", { name: "Bu hafta" });
    expect(pill.props.accessibilityState).toMatchObject({ selected: true });
    expect(screen.getByText("2")).toBeTruthy();
    await fireEvent.press(pill);
    expect(onPress).toHaveBeenCalled();
  });

  it("Badge always carries text, never only color", async () => {
    await render(<Badge label="3" tone="primary" accessibilityLabel="3 görev" />);
    expect(screen.getByText("3")).toBeTruthy();
    expect(screen.getByLabelText("3 görev")).toBeTruthy();
  });
});

const metrics = {
  frame: { x: 0, y: 0, width: 390, height: 844 },
  insets: { top: 47, left: 0, right: 0, bottom: 34 },
};

describe("overlays", () => {
  it("placeBelow keeps a popover inside the window", () => {
    const win = { width: 400, height: 800 };
    expect(
      placeBelow({ x: 20, y: 100, width: 80, height: 40 }, { width: 200, height: 100 }, win),
    ).toEqual({
      left: 20,
      top: 144,
    });
    // Too close to the bottom: above the anchor.
    expect(
      placeBelow({ x: 20, y: 760, width: 80, height: 30 }, { width: 200, height: 100 }, win).top,
    ).toBe(656);
    // Too far right: pushed left.
    expect(
      placeBelow({ x: 380, y: 10, width: 10, height: 10 }, { width: 200, height: 50 }, win).left,
    ).toBe(192);
  });

  it("Menu runs the chosen entry once and closes", async () => {
    const run = jest.fn();
    const onClose = jest.fn();
    function Harness() {
      const menu = useMenu();
      return (
        <Menu
          visible
          onClose={onClose}
          anchorRef={menu.anchorRef}
          label="Kart seçenekleri"
          entries={[
            { label: "Aç", onPress: run, shortcut: "↵" },
            "separator",
            { label: "Çöpe at", onPress: jest.fn(), danger: true },
          ]}
        />
      );
    }
    await render(<Harness />);
    await fireEvent.press(screen.getByRole("menuitem", { name: "Aç" }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(run).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("menuitem", { name: "Çöpe at" })).toBeTruthy();
  });

  it("Select opens its list and chooses an option", async () => {
    const onChange = jest.fn();
    await render(
      <Select
        label="Sütun"
        value="gelen"
        onChange={onChange}
        options={[
          { value: "gelen", label: "Gelen kutusu" },
          { value: "suruyor", label: "Sürüyor" },
        ]}
      />,
    );
    await fireEvent.press(screen.getByRole("combobox", { name: "Sütun" }));
    await fireEvent.press(screen.getByLabelText("Sürüyor"));
    expect(onChange).toHaveBeenCalledWith("suruyor");
  });

  it("useHoverIntent shows the tooltip only after 400 ms of rest", async () => {
    jest.useFakeTimers();
    const { result, rerender } = await renderHook(({ on }: { on: boolean }) => useHoverIntent(on), {
      initialProps: { on: false },
    });
    await rerender({ on: true });
    await act(() => jest.advanceTimersByTime(TOOLTIP_DELAY_MS - 10));
    expect(result.current).toBe(false);
    await act(() => jest.advanceTimersByTime(20));
    expect(result.current).toBe(true);
    await rerender({ on: false });
    expect(result.current).toBe(false);
    jest.useRealTimers();
  });

  it("ConfirmDialog cancels and confirms", async () => {
    const onCancel = jest.fn();
    const onConfirm = jest.fn();
    await render(
      <ConfirmDialog
        visible
        onCancel={onCancel}
        onConfirm={onConfirm}
        title="“Sürüyor” sütunu silinsin mi?"
        message="İçindeki 1 görev Gelen kutusuna taşınır. Bu işlem geri alınamaz."
        confirmLabel="Sütunu sil"
        cancelLabel="Vazgeç"
      />,
    );
    await fireEvent.press(screen.getByRole("button", { name: "Vazgeç" }));
    await fireEvent.press(screen.getByRole("button", { name: "Sütunu sil" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it("Dialog and Drawer close from their close button", async () => {
    const closeDialog = jest.fn();
    const closeDrawer = jest.fn();
    await render(
      <SafeAreaProvider initialMetrics={metrics}>
        <Dialog visible onClose={closeDialog} title="Yeni görev" closeLabel="Pencereyi kapat">
          <></>
        </Dialog>
        <Drawer visible onClose={closeDrawer} title="Görev" closeLabel="Paneli kapat">
          <></>
        </Drawer>
      </SafeAreaProvider>,
    );
    await fireEvent.press(screen.getAllByRole("button", { name: "Pencereyi kapat" })[0]!);
    await fireEvent.press(screen.getAllByRole("button", { name: "Paneli kapat" })[0]!);
    expect(closeDialog).toHaveBeenCalled();
    expect(closeDrawer).toHaveBeenCalled();
  });
});

describe("Toast (design)", () => {
  it("shows inside the window that is open, and over the app once it closes", async () => {
    let show: ReturnType<typeof useToast>["show"] = () => 0;
    function Grab() {
      show = useToast().show;
      return null;
    }
    const app = (visible: boolean) => (
      <SafeAreaProvider initialMetrics={metrics}>
        <ToastProvider>
          <Grab />
          <Drawer visible={visible} onClose={() => {}} title="Görev" closeLabel="Kapat">
            <></>
          </Drawer>
        </ToastProvider>
      </SafeAreaProvider>
    );
    const view = await render(app(true));
    await act(() => {
      show({ message: "Kaydedildi" });
    });
    expect(within(screen.getByTestId("theme-scope")).getByText("Kaydedildi")).toBeTruthy();
    expect(screen.getAllByText("Kaydedildi")).toHaveLength(1);
    await view.rerender(app(false));
    expect(screen.queryByTestId("theme-scope")).toBeNull();
    expect(screen.getByText("Kaydedildi")).toBeTruthy();
  });

  it("lasts 5 seconds and runs its undo action once", async () => {
    jest.useFakeTimers();
    const undo = jest.fn();
    let show: ReturnType<typeof useToast>["show"] = () => 0;
    function Grab() {
      show = useToast().show;
      return null;
    }
    await render(
      <SafeAreaProvider initialMetrics={metrics}>
        <ToastProvider>
          <Grab />
        </ToastProvider>
      </SafeAreaProvider>,
    );
    expect(DEFAULT_TOAST_DURATION).toBe(5000);
    await act(() => {
      show({
        message: "deneme8 tamamlandı",
        tone: "success",
        action: { label: "Geri al", onPress: undo },
      });
    });
    await fireEvent.press(screen.getByRole("button", { name: "Geri al" }));
    expect(undo).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("alert")).toBeNull();
    jest.useRealTimers();
  });
});
