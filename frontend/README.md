# Roopam Bag Mall — Desktop Frontend

React 19 + TypeScript + Vite 8 + Tailwind CSS 4 interface for the **Roopam Bag Mall** standalone Windows desktop application. Works both in Tauri 2 desktop mode (using dynamic loopback backend URL resolution via Tauri IPC) and browser dev mode (Vite `/api` proxy).

## Features

- **Desktop Integration**: Startup gate (`DesktopStartupGate`), dynamic Tauri IPC API base URL resolution (`src/api/apiConfig.ts`), offline-safe external link handling (`ExternalLink`), bundled local typography (`@fontsource/plus-jakarta-sans`, `@fontsource/playfair-display`), and native Windows file dialogs via `@tauri-apps/plugin-dialog`.
- **Storefront & Auth**: Public storefront showcase (`/home`), one-time initial owner setup (`/setup`), and role-protected staff login (`/login`).
- **Retail Operations**: Dashboard, catalog (products, categories, brands), suppliers, inventory ledger, purchases & supplier payments, POS billing with USB HID and PC camera barcode scanning, sales history/editing/cancellation, customer credit & due payments, and reports.
- **Administration (`ADMIN`)**: Staff account management (`/staff`) and offline `.zip` backup & restore (`/backups`).

## Local Development & Verification

Use Node.js 20.19+ or 22.12+. See the root [README.md](../README.md) for full backend, PostgreSQL, and Windows installer build instructions.

```powershell
npm ci
npm run dev
```

Checks and production build:

```powershell
npm run lint
npm run build
node --test tests/productScan.test.mjs tests/scannerRelay.test.mjs tests/apiConfig.test.mjs
```

Store address, phone, business hours, and Google Maps link configuration live in `src/config/storefrontConfig.ts`.
