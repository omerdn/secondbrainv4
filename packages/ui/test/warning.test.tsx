import { act, fireEvent, render, screen } from "@testing-library/react-native";
import { Pressable, Text } from "react-native";

import { InlineWarning, useViolation, WARNING_HOLD_MS } from "../src";

function Harness() {
  const violation = useViolation();
  return (
    <>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="break"
        onPress={() => {
          violation.flag();
        }}
      >
        <Text>break</Text>
      </Pressable>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="fix"
        onPress={() => {
          violation.dismiss();
        }}
      >
        <Text>fix</Text>
      </Pressable>
      <InlineWarning visible={violation.shown} message="Kural" />
    </>
  );
}

describe("contextual warnings (UX2)", () => {
  it("stays hidden until the rule is broken", async () => {
    await render(<Harness />);
    expect(screen.queryByText("Kural")).toBeNull();
  });

  it("appears on the attempt and hides itself after the hold", async () => {
    jest.useFakeTimers();
    await render(<Harness />);
    await fireEvent.press(screen.getByRole("button", { name: "break" }));
    expect(screen.getByText("Kural")).toBeOnTheScreen();
    await act(() => {
      jest.advanceTimersByTime(WARNING_HOLD_MS);
    });
    // The exit animation runs after the hold.
    await act(() => {
      jest.advanceTimersByTime(1000);
    });
    expect(screen.queryByText("Kural")).toBeNull();
    jest.useRealTimers();
  });

  it("hides at once when the rule is satisfied", async () => {
    jest.useFakeTimers();
    await render(<Harness />);
    await fireEvent.press(screen.getByRole("button", { name: "break" }));
    await fireEvent.press(screen.getByRole("button", { name: "fix" }));
    await act(() => {
      jest.advanceTimersByTime(1000);
    });
    expect(screen.queryByText("Kural")).toBeNull();
    jest.useRealTimers();
  });
});
