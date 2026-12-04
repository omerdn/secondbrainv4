import { act, renderHook } from "@testing-library/react-native";
import { AccessibilityInfo, Animated } from "react-native";

import { animateTo, duration, useEntrance } from "../src";

const read = (value: Animated.Value) =>
  (value as unknown as { __getValue: () => number }).__getValue();

afterEach(() => {
  jest.restoreAllMocks();
  jest.useRealTimers();
});

describe("motion helpers (UX7, T7.6.15)", () => {
  it("jumps to the end at once when motion is reduced", () => {
    const value = new Animated.Value(0);
    const onEnd = jest.fn();
    animateTo(value, 1, { reduced: true, onEnd });
    expect(read(value)).toBe(1);
    expect(onEnd).toHaveBeenCalledTimes(1);
  });

  it("glides with the token duration otherwise", async () => {
    jest.useFakeTimers();
    const value = new Animated.Value(0);
    const onEnd = jest.fn();
    animateTo(value, 1, { reduced: false, onEnd });
    expect(onEnd).not.toHaveBeenCalled();
    await act(async () => {
      jest.advanceTimersByTime(duration.fast + 50);
      await Promise.resolve();
    });
    expect(read(value)).toBe(1);
    expect(onEnd).toHaveBeenCalledTimes(1);
  });

  it("enters each time a surface opens and is still with reduced motion", async () => {
    jest.spyOn(AccessibilityInfo, "isReduceMotionEnabled").mockResolvedValue(true);
    const hook = await renderHook(({ visible }: { visible: boolean }) => useEntrance(visible), {
      initialProps: { visible: false },
    });
    expect(read(hook.result.current)).toBe(0);
    await hook.rerender({ visible: true });
    // The system setting arrives after the first render.
    await act(async () => {
      await Promise.resolve();
    });
    expect(read(hook.result.current)).toBe(1);
    await hook.rerender({ visible: false });
    expect(read(hook.result.current)).toBe(0);
  });
});
