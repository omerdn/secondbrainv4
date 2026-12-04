/**
 * Jest stand-in for the editor WebView page. The real `src/lib/editor/native/editorHtml.js` is a
 * build output kept out of git (Metro builds it, see `metro.config.js`), so CI has no copy.
 */
export const editorHtml = "<!DOCTYPE html><html><body></body></html>";
