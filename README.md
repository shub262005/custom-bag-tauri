# Roopam Bag Mall — Desktop Inventory & POS System

**Roopam Bag Mall** is a standalone, offline-first Windows 10/11 desktop application for in-store retail inventory, billing/POS, procurement, customer credit tracking, reporting, and local data backup & restore. Built around **Tauri 2 (Rust)**, **React 19 + TypeScript**, **Java 21 + Spring Boot 3.3.3**, and an embedded **PostgreSQL 18** database, it runs end-to-end on a store PC with zero external server or internet requirement for local operations.

---

## About the Project

Roopam Bag Mall is designed for single-store retail luggage and bag operations (*Roopam Store Bag Mall — Since 1967*):
- **Single-Installer Desktop Deployment**: Distributed as a Windows NSIS `.exe` installer bundling the desktop shell, a custom trimmed Java 21 runtime (`jlink`), the Spring Boot backend JAR, and self-contained PostgreSQL 18 binaries—end users do not install Java or PostgreSQL separately.
- **Offline-First & Self-Contained**: Embedded typography (`@fontsource/plus-jakarta-sans`, `@fontsource/playfair-display`), local database initialization, local image storage, and offline-aware external links (Google Maps / review links gracefully notify when offline).
- **Localhost-Only Security**: Both PostgreSQL (`127.0.0.1:54329`) and Spring Boot (`127.0.0.1` ephemeral port) bind strictly to loopback, use per-installation generated credentials and JWT secrets, guard first-run admin bootstrap with an ephemeral one-time setup token (`X-Setup-Token`), and terminate cleanly on exit via a Windows Job Object (`KILL_ON_JOB_CLOSE`).
- **One-Click Local Backup & Restore**: Creates portable `.zip` snapshots containing a consistent `pg_dump` database archive, `uploads/`, and manifest metadata, with pre-restore safety snapshots and USB export/import support.

---

## Technology Stack

| Layer | Technologies |
|---|---|
| **Desktop Shell** | Tauri 2, Rust, `tauri-plugin-single-instance`, `tauri-plugin-dialog`, `tauri-plugin-opener`, Win32 Job Objects, NSIS Windows Installer |
| **Frontend** | React 19, TypeScript, Vite 8, Tailwind CSS 4, React Router, TanStack Query, Axios, `@zxing/browser`, jsPDF, Lucide, Fontsource |
| **Backend** | Java 21, Spring Boot 3.3.3, Spring Security + OAuth2 Resource Server (JWT), BCrypt, Spring Data JPA / Hibernate 6, Jakarta Validation |
| **Database** | Bundled PostgreSQL 18.6, Flyway migrations (`V1`–`V10`), Hibernate schema validation |

---

## Key Modules & Capabilities

- **First-Run Owner Setup (`/setup`)**: Creates the initial `ADMIN` account on a fresh installation using a desktop-issued one-time local setup token.
- **Public Store Showcase (`/home`)**: Displays store branding, address/hours, product categories, and popular bag brands without requiring login.
- **Staff Accounts (`/staff`)**: `ADMIN`-only user management to create staff accounts (`ADMIN`, `INVENTORY_MANAGER`, `CASHIER`), update roles, activate/deactivate accounts, and reset passwords (guards against deactivating or demoting the last active `ADMIN`).
- **Catalog & Inventory**: Products (with SKU, barcode, and local uploaded images), Categories, Brands, Suppliers, and full Inventory Ledger audit history (`/inventory`, `/inventory/history`).
- **POS & Sales (`/sales/pos`, `/sales`)**: Counter billing, tax/discount calculation, invoice PDF export, sales editing/cancellation with transactional stock restoration, USB/Bluetooth HID barcode scanning, and local PC camera barcode/QR scanning. *(Network LAN phone scanning is disabled in the desktop build via `LAN_PHONE_SCANNER_ENABLED=false`.)*
- **Purchases & Customers**: Supplier purchase orders & payments (`/purchases`), retail customer directory (`/customers`), credit tracking, and due-payment collections (`/sales/due-payments`).
- **Reports (`/reports`)**: Daily sales, date-range analytics, by-product/by-category/by-payment-method breakdowns, and cancelled transaction audit views.
- **Offline Backup & Restore (`/backups`)**: `ADMIN`-only archive creation, `.zip` export to external drives, integrity-checked restore (`pg_restore --list`, automatic `pre-restore-*.zip` safety snapshot, graceful backend restart), and folder inspection.

---

## Role Matrix

| Capability | Anonymous | `CASHIER` | `INVENTORY_MANAGER` | `ADMIN` |
|---|:---:|:---:|:---:|:---:|
| Public Storefront (`/home`) & Setup (`/setup`, uninitialized only) | Yes | Yes | Yes | Yes |
| Dashboard, POS, Sales History/Edit, Customers & Due Payments | No | Yes | Yes | Yes |
| Products, Categories, Brands, Suppliers, Inventory, Purchases | No | No | Yes | Yes |
| Reports & Sales/Purchase Cancellation | No | No | Yes | Yes |
| Staff Accounts (`/staff`) & Backup/Restore (`/backups`) | No | No | No | Yes |

---

## Windows Desktop Data Layout

All persistent runtime data is stored outside the program installation folder under `%LOCALAPPDATA%\RoopamBagMall\`:

```text
%LOCALAPPDATA%\RoopamBagMall\
├── postgres\          # PostgreSQL 18 database cluster (initialized via initdb)
├── uploads\           # Product images and uploaded assets
├── backups\           # Portable .zip backup archives & automatic pre-restore snapshots
├── config\
│   └── settings.json  # Generated per-install JWT secret, DB user/password, preferred PG port
└── logs\
    ├── postgres.log
    ├── postgres-init.log
    ├── backend.log
    └── backend-console.log
```

Reinstalling or upgrading over an existing installation folder updates the application binaries without touching `%LOCALAPPDATA%\RoopamBagMall\`.

---

## API Overview

All REST endpoints are served locally under `/api/v1`:

| Area | Endpoints |
|---|---|
| Health & Lifecycle | `GET /health`, `POST /internal/shutdown` (`X-Internal-Token`) |
| Setup & Auth | `GET /setup/status`, `POST /setup/admin` (`X-Setup-Token`), `POST /auth/login`, `GET /auth/me` |
| Staff Management | `GET/POST /users`, `PATCH /users/{id}/role`, `PATCH /users/{id}/status`, `POST /users/{id}/reset-password` |
| Public Storefront | `GET /public/storefront/brands`, `GET /public/storefront/categories` |
| Catalog & Suppliers | `/products`, `/categories`, `/brands`, `/suppliers` |
| Inventory & Purchases | `/inventory-transactions`, `/purchases`, `/{id}/payments`, `PATCH /purchases/{id}/cancel` |
| Sales, Customers & Reports | `/sales`, `/sales/dashboard`, `/customers`, `/customers/{id}/repayments`, `/sales/due`, `/sales/reports/*` |

---

## Development & Building the Windows Installer

### Prerequisites
- **Java 21** (e.g., Eclipse Temurin JDK 21 with `jlink` and `jmods`) & **Maven 3.9+**
- **Node.js 20.19+ / 22.12+** & `npm`
- **Rust toolchain (`rustc` / `cargo`)** & **Visual Studio 2022 Build Tools (MSVC C++ x64)**
- **PostgreSQL 18** (for staging bundled binaries and optional Postgres regression tests)

### 1. Run in Development Mode
Terminal 1 (Spring Boot backend with `dev` profile on port `8080`):
```powershell
mvn spring-boot:run "-Dspring-boot.run.profiles=dev"
```
Terminal 2 (React dev server on `http://localhost:5173`, proxying `/api` to `8080`):
```powershell
cd frontend
npm ci
npm run dev
```

### 2. Stage Bundled Runtimes & Build the NSIS `.exe` Installer
From the repository root:
```powershell
# 1. Build backend JAR, trimmed Java 21 JRE (jlink), and minimal PostgreSQL 18 runtime into src-tauri/resources/
powershell -ExecutionPolicy Bypass -File .\scripts\prepare-desktop-resources.ps1

# 2. Build frontend production bundle, Rust release binary, and Windows NSIS installer
.\frontend\node_modules\.bin\tauri.cmd build --bundles nsis
```
The distributable installer is written to:
`src-tauri/target/release/bundle/nsis/Roopam Bag Mall_1.0.0_x64-setup.exe`

---

## Running Tests

```powershell
# Backend unit & controller security tests
mvn clean test

# Optional PostgreSQL regression tests against local DB
mvn test "-DrunPostgresRegression=true" "-Dauth.postgres.tests=true" "-Dauthorization.postgres.tests=true" "-Dsales.postgres.tests=true" "-Dpurchases.postgres.tests=true"

# Frontend lint, TypeScript/Vite build, and Node unit tests
npm --prefix frontend run lint
npm --prefix frontend run build
Push-Location frontend; node --test tests/productScan.test.mjs tests/scannerRelay.test.mjs tests/apiConfig.test.mjs; Pop-Location

# Rust desktop shell & backup unit tests (run inside src-tauri/)
Push-Location src-tauri; cargo test; Pop-Location
```
