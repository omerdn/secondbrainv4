/**
 * Tests run in Turkish, the default language, regardless of the machine's locale. Tests that
 * need another language switch explicitly.
 */
jest.mock("expo-localization", () => ({
  getLocales: () => [{ languageTag: "tr-TR", languageCode: "tr" }],
}));

// NetInfo's native module does not exist under Jest.
jest.mock("@react-native-community/netinfo", () => ({
  __esModule: true,
  default: {
    configure: () => undefined,
    addEventListener: () => () => undefined,
    fetch: () => Promise.resolve({ isConnected: true }),
  },
}));

// The page editor's WebView (T4.2.2) has no native module under Jest; screens render it empty.
jest.mock("react-native-webview", () => {
  const WebView = () => null;
  return { __esModule: true, default: WebView, WebView };
});

// 10tap-editor ships images Jest cannot load; screens get an editor that never becomes ready.
// `page-editor.test.tsx` replaces this with a recording stand-in.
jest.mock("@10play/tentap-editor", () => {
  const bridge = {};
  return {
    BridgeExtension: class {},
    TenTapStartKit: [],
    HistoryBridge: bridge,
    ImageBridge: bridge,
    ColorBridge: bridge,
    HighlightBridge: bridge,
    DEFAULT_TOOLBAR_ITEMS: [],
    useEditorBridge: () => ({}),
    useBridgeState: () => ({ isReady: false }),
    RichText: () => null,
    Toolbar: () => null,
  };
});
