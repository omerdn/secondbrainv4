import { act, fireEvent, render, screen } from "@testing-library/react-native";
import { useState } from "react";
import { Text } from "react-native";

import {
  DATE_FORMATS,
  DateField,
  formatDayAs,
  formatInstantDay,
  isComplete,
  localDayOf,
  maskDayAs,
  monthGrid,
  parseDayAs,
  setDateFormat,
} from "@/lib/dates";
import { i18n } from "@/lib/i18n";

describe("date format (UX9)", () => {
  it("writes a day in each of the four formats", () => {
    expect(DATE_FORMATS.map((f) => formatDayAs("2026-12-31", f))).toEqual([
      "31.12.2026",
      "2026.12.31",
      "12/31/2026",
      "2026-12-31",
    ]);
    expect(formatDayAs("", "dd.mm.yyyy")).toBe("");
    expect(formatDayAs("06.1", "dd.mm.yyyy")).toBe("06.1");
  });

  it("reads a day back in each format, and round-trips", () => {
    for (const format of DATE_FORMATS) {
      for (const day of ["2026-01-05", "2024-02-29", "1999-12-31"]) {
        expect(parseDayAs(formatDayAs(day, format), format)).toBe(day);
      }
    }
    expect(parseDayAs("6.1.2026", "dd.mm.yyyy")).toBe("2026-01-06");
    expect(parseDayAs("06012026", "dd.mm.yyyy")).toBe("2026-01-06");
    expect(parseDayAs("01/06/2026", "mm/dd/yyyy")).toBe("2026-01-06");
  });

  it("rejects impossible, unfinished and misordered days", () => {
    expect(parseDayAs("31.02.2026", "dd.mm.yyyy")).toBeNull();
    expect(parseDayAs("29.02.2025", "dd.mm.yyyy")).toBeNull();
    expect(parseDayAs("13/01/2026", "mm/dd/yyyy")).toBeNull();
    expect(parseDayAs("06.12", "dd.mm.yyyy")).toBeNull();
    expect(parseDayAs("2026.12.06", "dd.mm.yyyy")).toBeNull();
    expect(parseDayAs("", "dd.mm.yyyy")).toBeNull();
    expect(parseDayAs("2026-13-01", "yyyy-mm-dd")).toBeNull();
  });

  it("puts in the separators as the user types", () => {
    expect(maskDayAs("0", "dd.mm.yyyy")).toBe("0");
    expect(maskDayAs("06", "dd.mm.yyyy")).toBe("06");
    expect(maskDayAs("061", "dd.mm.yyyy")).toBe("06.1");
    expect(maskDayAs("06122026", "dd.mm.yyyy")).toBe("06.12.2026");
    expect(maskDayAs("061220269", "dd.mm.yyyy")).toBe("06.12.2026");
    expect(maskDayAs("20261", "yyyy.mm.dd")).toBe("2026.1");
    expect(maskDayAs("123", "mm/dd/yyyy")).toBe("12/3");
    expect(maskDayAs("2026-12", "yyyy-mm-dd")).toBe("2026-12");
    // A pasted ISO day is rewritten in the format.
    expect(maskDayAs("2026-12-06", "dd.mm.yyyy")).toBe("06.12.2026");
    expect(isComplete("06.12.2026")).toBe(true);
    expect(isComplete("06.12.202")).toBe(false);
  });

  it("lays a month out in weeks from Monday", () => {
    const weeks = monthGrid("2026-12");
    // 1 December 2026 is a Tuesday.
    expect(weeks[0]).toEqual([
      null,
      "2026-12-01",
      "2026-12-02",
      "2026-12-03",
      "2026-12-04",
      "2026-12-05",
      "2026-12-06",
    ]);
    expect(weeks.flat().filter((d) => d !== null)).toHaveLength(31);
    expect(weeks.every((w) => w.length === 7)).toBe(true);
  });

  it("writes an instant as the device's day", () => {
    const local = new Date(2026, 11, 6, 23, 30);
    expect(localDayOf(local)).toBe("2026-12-06");
    expect(formatInstantDay(local, "mm/dd/yyyy")).toBe("12/06/2026");
  });
});

function Form({ initial = "" }: { initial?: string }) {
  const [value, setValue] = useState(initial);
  return (
    <>
      <DateField label="Başlangıç" value={value} onChange={setValue} />
      <DateValue value={value} />
    </>
  );
}

function DateValue({ value }: { value: string }) {
  return <Text testID="value">{value}</Text>;
}

describe("DateField (UX9)", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("tr");
    await act(() => {
      setDateFormat("dd.mm.yyyy");
    });
  });

  const mount = (initial?: string) =>
    render(<Form {...(initial !== undefined ? { initial } : {})} />);

  it("masks the digits and hands the form an ISO day", async () => {
    await mount();
    const field = screen.getByLabelText("Başlangıç");
    await fireEvent.changeText(field, "061");
    expect(field).toHaveProp("value", "06.1");
    expect(screen.getByTestId("value")).toHaveTextContent("06.1");
    await fireEvent.changeText(field, "06122026");
    expect(field).toHaveProp("value", "06.12.2026");
    expect(screen.getByTestId("value")).toHaveTextContent("2026-12-06");
  });

  it("warns beside the field about a day that does not exist", async () => {
    await mount();
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "31022026");
    expect(screen.getByText("Böyle bir tarih yok.")).toBeTruthy();
  });

  it("redraws a loaded day when the format changes", async () => {
    await mount("2026-12-31");
    const field = screen.getByLabelText("Başlangıç");
    expect(field).toHaveProp("value", "31.12.2026");
    await act(() => {
      setDateFormat("mm/dd/yyyy");
    });
    expect(field).toHaveProp("value", "12/31/2026");
    expect(field).toHaveProp("placeholder", "AA/GG/YYYY");
  });

  it("picks a day from the calendar", async () => {
    await mount("2026-12-31");
    await fireEvent.press(screen.getByLabelText("Takvimden seç: Başlangıç"));
    expect(screen.getByText(/Aralık 2026/)).toBeTruthy();
    await fireEvent.press(screen.getByLabelText("Önceki ay"));
    expect(screen.getByText(/Kasım 2026/)).toBeTruthy();
    await fireEvent.press(screen.getByLabelText("15.11.2026"));
    expect(screen.getByTestId("value")).toHaveTextContent("2026-11-15");
    expect(screen.getByLabelText("Başlangıç")).toHaveProp("value", "15.11.2026");
  });
});
