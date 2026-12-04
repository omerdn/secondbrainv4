import { render, screen } from "@testing-library/react-native";
import { Text } from "react-native";

import { FIELD_MIN_WIDTH, FieldRow, SPLIT_ASIDE_MIN_WIDTH, SplitLayout } from "../src";

describe("SplitLayout (UX3, T7.6.7)", () => {
  it("puts the meta fields in a narrower aside that may wrap below the main content", async () => {
    await render(<SplitLayout main={<Text>main</Text>} aside={<Text>meta</Text>} />);
    const aside = screen.getByTestId("split-aside");
    expect(aside).toHaveStyle({ flexBasis: SPLIT_ASIDE_MIN_WIDTH, flexShrink: 1 });
    expect(screen.getByText("main")).toBeTruthy();
    expect(screen.getByText("meta")).toBeTruthy();
  });

  it("is a single column without an aside", async () => {
    await render(<SplitLayout main={<Text>main</Text>} aside={null} />);
    expect(screen.queryByTestId("split-aside")).toBeNull();
    expect(screen.getByText("main")).toBeTruthy();
  });
});

describe("FieldRow", () => {
  it("gives every field the same wrapping basis and skips empty slots", async () => {
    await render(
      <FieldRow>
        <Text>start</Text>
        {null}
        <Text>end</Text>
      </FieldRow>,
    );
    const slots = screen.getAllByTestId("field-row-slot");
    expect(slots).toHaveLength(2);
    for (const slot of slots) {
      expect(slot).toHaveStyle({ flexBasis: FIELD_MIN_WIDTH, flexShrink: 1 });
    }
  });
});
