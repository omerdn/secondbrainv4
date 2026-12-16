# @secondbrain/api-client

> **Old client (ADR-0032):** this package is frozen and is removed in T8.9.7.

Typed HTTP client for the API (T0.4.4). Types come from `@secondbrain/api-types` (generated from the Rust DTOs), so a broken server contract breaks the client's typecheck.

- **`ApiClient`**: JSON requests and responses. Every error is an `ApiError` (`code`: the server's codes plus `network` and `unknown`, `status`, field errors `fields`, `retryAfter`, `retryable`).
- **Identity**: on the web an `HttpOnly` cookie (`credentials: "include"`) and `X-CSRF-Token` on mutations; on native `Authorization: Bearer` (ARCHITECTURE §15).
- **Idempotency** (ADR-0003, ARCHITECTURE §10.2): every mutation carries an `Idempotency-Key`. `useIdempotentMutation` reuses the same key when a failed send is repeated with the same input (the server returns the stored result; the operation is not applied twice). A new key is made when the input changes or after a success.
- **TanStack Query**: `createQueryClient()`: no offline queue (`networkMode: "always"`); queries are retried at most twice and only on retryable errors; mutations are never retried automatically.
- **React**: `ApiProvider`, `useApi()`, `useIdempotentMutation()` (`@secondbrain/api-client/react`).

React Native (Hermes) has no Web Crypto: the app gives `ApiClient` and `ApiProvider` a key generator based on `expo-crypto` (`apps/client/src/lib/api.ts`).
