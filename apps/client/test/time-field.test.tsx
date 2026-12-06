import { fireEvent, render, screen } from "@testing-library/react-native";
import { useState } from "react";
import { Text } from "react-native";

import { TimeField } from "@/features/routines/TimeField";
import { i18n } from "@/lib/i18n";

function Form() {
  const [time, setTime] = useState({ hour: "", minute: "" });
  return (
    <>
      <TimeField
        label="Hatırlatma saati"
        hour={time.hour}
        minute={time.minute}
        onChange={(hour, minute) => {
          setTime({ hour, minute });
        }}
      />
      <Text testID="time">{`${time.hour}:${time.minute}`}</Text>
    </>
  );
}

describe("reminder time field (R13, T7.7.11)", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("tr");
  });

  it("types digits only, two at most, in each field", async () => {
    await render(<Form />);
    await fireEvent.changeText(screen.getByLabelText("Hatırlatma saati: Saat"), "0a75");
    await fireEvent.changeText(screen.getByLabelText("Hatırlatma saati: Dakika"), "3");
    expect(screen.getByTestId("time")).toHaveTextContent("07:3");
  });

  it("carries digits typed on past the hour into the minute", async () => {
    await render(<Form />);
    await fireEvent.changeText(screen.getByLabelText("Hatırlatma saati: Saat"), "0730");
    expect(screen.getByTestId("time")).toHaveTextContent("07:30");
  });

  it("moves with the arrow buttons and the keyboard arrows, wrapping around", async () => {
    await render(<Form />);
    await fireEvent.press(screen.getByLabelText("Saati azalt"));
    expect(screen.getByTestId("time")).toHaveTextContent("23:");
    await fireEvent.press(screen.getByLabelText("Saati artır"));
    expect(screen.getByTestId("time")).toHaveTextContent("00:");
    const minute = screen.getByLabelText("Hatırlatma saati: Dakika");
    await fireEvent(minute, "keyPress", {
      nativeEvent: { key: "ArrowDown" },
      preventDefault: () => undefined,
    });
    expect(screen.getByTestId("time")).toHaveTextContent("00:59");
    await fireEvent.press(screen.getByLabelText("Dakikayı artır"));
    expect(screen.getByTestId("time")).toHaveTextContent("00:00");
  });

  it("is a spin button a screen reader can adjust", async () => {
    await render(<Form />);
    const hour = screen.getByLabelText("Hatırlatma saati: Saat");
    expect(hour).toHaveProp("role", "spinbutton");
    await fireEvent(hour, "accessibilityAction", { nativeEvent: { actionName: "increment" } });
    expect(screen.getByTestId("time")).toHaveTextContent("01:");
  });
});
