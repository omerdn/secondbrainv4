/** @type {import('jest').Config} */
export default {
  // iOS resolution (`*.native.tsx`); web-only logic lives in pure functions tested here too.
  preset: "jest-expo",
  testMatch: ["<rootDir>/test/**/*.test.{ts,tsx}"],
  moduleNameMapper: {
    // A build output kept out of git (see test/support/editorHtml.ts).
    "(^|/)native/editorHtml$": "<rootDir>/test/support/editorHtml.ts",
    "^@/(.*)$": "<rootDir>/src/$1",
  },
  setupFiles: ["<rootDir>/test/support/setup.ts"],
};
