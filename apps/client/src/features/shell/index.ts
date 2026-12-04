/** Public surface of the app shell (T0.4.6). */
export { AppShell } from "./AppShell";
export { MoreScreen } from "./MoreScreen";
export {
  activeTab,
  type Destination,
  destinations,
  isActive,
  moreItems,
  type Section,
  settings,
  sidebarDestinations,
  tabs,
} from "./nav";
export { type ShellAccount } from "./UserMenu";
export { topBarDestinations } from "./TopBar";
export { PlaceholderScreen, Screen, type ScreenFrame, ScreenFrameContext } from "./Screen";
export { type NavBadges, NavBadgesContext } from "./badges";
