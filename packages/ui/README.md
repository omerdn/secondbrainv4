# @secondbrain/ui

> **Old client (ADR-0032):** this package is frozen and is removed in T8.9.7.

Design system (ADR-0017): tokens, themes and React Native components.

- `src/tokens.ts`: color palette, semantic colors (light/dark), typography, spacing, corner radii.
- `src/theme.ts`: theme → CSS variables (`--color-*`, `R G B` channels). The team color is `--color-team`, and a readable text color on it is `--color-team-foreground`.
- `src/tailwind-preset.ts`: NativeWind/Tailwind preset. Color classes are bound to the variables (`bg-background`, `text-foreground`, `bg-team`…), so the classes stay the same when the theme changes; no `dark:` variant is needed.

In the app the theme is applied by `ThemeProvider` in `apps/client`, through NativeWind's `vars()`.

## Components (T0.4.3)
`Text`, `Button`, `Input`, `Card`, `Sheet` (a page from the bottom on a phone, a dialog on a wide screen), `Toast` (`ToastProvider` + `useToast`), `Avatar`, `TagChip` (team tags filled with the team color, personal tags outlined; PRD E3), `EmptyState`.

- React Native components only; no behaviour that depends on hover (ADR-0012).
- Every component defines accessibility roles and labels. Texts (e.g. "Close") are props; the caller translates them (`apps/client/src/lib/i18n`, T0.4.7).
- In portals (`Modal` on the web) `ThemeScope` applies the theme variables again.
- Development gallery: `/dev/components` in the client (only in `__DEV__`).
- Tests: `jest-expo` + React Native Testing Library (`test/`).

Note (development): on iOS the yellow LogBox warning strip covers the bottom of the screen, so a sheet's footer seems missing. The warning comes from NativeWind's use of `ImageBackground`; dismissing the strip shows the content. Production builds have no strip.
