# Decision map
repo: Roopam Store Bag Mall | built from: 51429e5 | date: 2026-11-05
root problem: (To be refined with user input: Managing retail store stock/sales while allowing customers to customize and quote bespoke bags in 3D without inventory/ordering confusion)

## D1. Schema evolution and database consistency across environments
- Problem: How to reproducibly set up, evolve, and validate relational database schemas across different developer machines and deployments without data loss or drift between entity models and live tables.
- Given: A relational database (PostgreSQL) and an object-relational mapping layer (Hibernate / Spring Data JPA).
- Constraints, in order:
  1. Letting the ORM auto-generate or alter tables on startup (`ddl-auto=update`) causes unpredictable schema mutations, silent column drops, or unversioned state in production -> breaks: automated ORM table mutation.
  2. Running ad-hoc SQL scripts manually by developers causes environment drift, missed constraints/indexes, and out-of-order execution -> breaks: manual unversioned SQL script execution.
- Decision: Versioned migration ledger, executing ordered immutable SQL migration scripts on startup and validating application schema compatibility against live tables.
- Options:
  1. ORM auto-DDL (`ddl-auto=update`): zero initial setup, but risks unintended table alteration or silent data loss on schema changes.
  2. Manual documentation-driven SQL scripts: simple to write initially, but vulnerable to human error, environment drift, and unrepeatable migrations.
  3. Versioned immutable migration ledger (Flyway V1–V13) with JPA validation mode (`ddl-auto=validate`): enforces strict, ordered, recorded schema evolution tracked in `flyway_schema_history`.
- Evidence: commit d1c1801 "chore: add Flyway database migrations", files src/main/resources/db/migration/V1__initial_schema.sql, src/main/resources/application.properties, pom.xml

## D2. Race-safe stock tracking and historical auditability
- Problem: How to track store inventory so that every addition, deduction, or adjustment is fully accountable and resilient against concurrent update overwrites.
- Given: Product records with stock counters stored in a relational database.
- Constraints, in order:
  1. Direct in-place updates of a single mutable counter field suffer from concurrent read-modify-write lost updates under simultaneous checkouts or restocks -> breaks: updating product stock count directly from in-memory calculations.
  2. Retail store auditing requires knowing exactly who changed inventory, when, why, and in response to which transaction or shrinkage event -> breaks: modifying stock without an immutable historical event record.
- Decision: Append-only inventory transaction ledger combined with database row locking, where every stock mutation synchronously records an immutable transaction event capturing quantity before and after under a pessimistic lock.
- Options:
  1. Single mutable stock column: trivial to query, but loses all historical context and suffers from concurrent race condition overwrites.
  2. Pure event sourcing (computing current stock by aggregating all historical events on every read): complete audit log, but expensive query performance for inventory balance lookups.
  3. Hybrid materialized balance with append-only ledger and pessimistic locking: locks product row with `SELECT ... FOR UPDATE`, updates current stock, and writes an immutable `InventoryTransaction` event.
- Evidence: commit ebb8d3a "feat: complete inventory management frontend", files src/main/java/com/inventory/inventorymanagement/entity/InventoryTransaction.java, src/main/java/com/inventory/inventorymanagement/service/impl/InventoryTransactionServiceImpl.java, src/main/resources/db/migration/V3__create_inventory_transactions_table.sql

## D3. Multi-item checkout atomicity and deadlock prevention
- Problem: How to process retail point-of-sale checkouts containing multiple distinct products without deadlocking under concurrent cashier usage or leaving partial stock states upon failure.
- Given: Inventory ledger service, product catalog, and multi-line POS carts.
- Constraints, in order:
  1. If two concurrent transactions attempt to lock the same products in different sequences, database connection threads deadlock -> breaks: locking products in the arbitrary order received from the client cart.
  2. If a checkout fails midway (e.g. stock shortfall on the last item), partial deductions must not persist in the database -> breaks: non-transactional procedural updates.
  3. Post-sale cancellations must restore inventory without erasing or mutating original financial records -> breaks: deleting sale rows or updating past transaction amounts destructively.
- Decision: Ordered resource acquisition within an atomic transaction boundary combined with a compensating transaction lifecycle, sorting product IDs deterministically before acquiring row locks, and handling cancellations via compensating stock reversals and append-only audit history.
- Options:
  1. Unordered locking with transaction retry: detects deadlocks and retries, but increases latency, lock contention, and complexity under high counter traffic.
  2. Optimistic locking with version columns: works for low contention, but causes frequent transaction rollback errors during peak retail rush hours.
  3. Deterministic lock ordering with compensating lifecycle: sorts unique product IDs in ascending order before `SELECT ... FOR UPDATE`, guaranteeing cycle-free locking; records `SaleAuditHistory` and compensating `InventoryTransaction` on cancellation.
- Evidence: commit ca8d531 "feat: complete Phase 7 (Sales/POS), Phase 8 (Dashboard), and Phase 9 (Reports)", files src/main/java/com/inventory/inventorymanagement/service/impl/SaleServiceImpl.java, src/main/java/com/inventory/inventorymanagement/entity/SaleAuditHistory.java, src/main/resources/db/migration/V7__create_sales_management_tables.sql

## D4. Dual-audience security boundary and stateless authorization
- Problem: How to authenticate and separate public e-commerce customers from internal retail store staff across different devices without maintaining server session state.
- Given: REST API consumed by a single-page web application and remote mobile scanner devices.
- Constraints, in order:
  1. Stateful HTTP sessions consume backend memory, complicate deployment scaling, and introduce cross-site request forgery risks for REST clients -> breaks: stateful server-managed servlet sessions (`JSESSIONID`).
  2. External customers must be able to register and manage their own bespoke bag requests, but must be strictly prevented from accessing inventory, POS sales, supplier costs, or admin reviews -> breaks: uniform authenticated access without role separation.
  3. Cashiers need point-of-sale checkout access but must not alter catalog supplier costs, view profit margins, or delete sales history -> breaks: coarse staff privilege flags.
- Decision: Stateless token-based authentication with role-based access control, issuing cryptographically signed bearer JWTs encoding user identity and hierarchical roles, enforced via declarative security filter chains.
- Options:
  1. Stateful HTTP session cookies: simple for traditional multi-page apps, but requires server session storage, sticky routing, and CSRF protection headers for cross-origin callers.
  2. Static API keys: easy to configure, but cannot safely represent expiring user identities, self-service customer registration, or fine-grained role scopes.
  3. Stateless JWT bearer tokens with role filter chains: verified by cryptographic keys (`NimbusJwtDecoder`), evaluated against URL path matchers (`/api/v1/custom-bag-requests/mine/**` vs `/admin/**`).
- Evidence: commit 0a1f2b7 "feat: add JWT authentication and role authorization", files src/main/java/com/inventory/inventorymanagement/security/SecurityConfig.java, src/main/java/com/inventory/inventorymanagement/security/JwtAuthenticationFilter.java, src/main/java/com/inventory/inventorymanagement/entity/UserRole.java

## D5. Interactive 3D bag customization and scene decoupling
- Problem: How to let customers interactively customize complex 3D bag models (materials, colors, sizes, compartments, custom text, and uploaded logos) in real time without freezing the browser UI or crashing on devices without 3D support.
- Given: React-based frontend single-page application.
- Constraints, in order:
  1. Loading heavy static 3D model files (GLTF/OBJ) over the network for every bag permutation causes bandwidth lag, 404 risks, and cannot procedurally adjust dimensions or compartments -> breaks: downloading static pre-baked 3D model assets from a server.
  2. Binding imperative Three.js render loops directly into form input state causes high CPU re-render overhead, memory leaks, and page crashes on unsupported hardware -> breaks: imperative canvas manipulation inside React form components.
- Decision: Declarative procedural scene graph with error boundary isolation, generating parametric meshes from a single configuration state object in React Three Fiber and rendering uploaded logos onto dynamic canvas textures.
- Options:
  1. Layered 2D canvas / PNG image compositor: lightweight and compatible everywhere, but lacks real-time 3D rotation, dynamic perspective, and realistic material reflectance.
  2. Imperative Three.js script inside an HTML `<canvas>`: full 3D capability, but difficult to synchronize with React state and prone to animation loop leaks on component unmount.
  3. Declarative procedural scene graph (React Three Fiber) with error boundary fallback: generates meshes procedurally (`ClassicBackpackModel`, `LaptopBagModel`, `DuffelBagModel`, `ToteBagModel`, `SlingBagModel`), updates reactively via props, and falls back gracefully when WebGL is unavailable.
- Evidence: commit 7f5949c "feat: add 3D custom bag designer", files frontend/src/features/custom-bag/three/CustomBagDesigner.tsx, frontend/src/features/custom-bag/three/BagPreview3D.tsx, frontend/src/features/custom-bag/three/ClassicBackpackModel.tsx

## D6. Split estimation and server-authoritative bespoke request queue
- Problem: How to provide instant price feedback to customers designing bespoke bags while preventing price tampering and preventing custom inquiries from interfering with retail inventory and counter sales.
- Given: 3D custom bag configuration state, retail product catalog, and order database.
- Constraints, in order:
  1. Bespoke custom bags are manufactured to order and do not correspond to existing pre-stocked SKU units -> breaks: creating catalog product items or reserving physical inventory upon request submission.
  2. Relying on client-submitted prices allows malicious or accidental price tampering via manipulated network requests -> breaks: trusting client-provided pricing in submitted requests.
- Decision: Detached inquiry queue with server-authoritative pricing recalculation, running a client-side pricing mirror for instant UI feedback while independently recalculating all pricing rules on the server and routing requests to an admin review workflow.
- Options:
  1. Client-trusted price calculation: immediate UI feedback, but vulnerable to tampering and stale business logic.
  2. Direct POS sale creation for custom bags: unifies order processing, but corrupts inventory stock balances and confuses cashiers with unmanufactured items.
  3. Detached inquiry pipeline with server recalculation: client runs `customBagPricing.ts` for instant preview; server recalculates exact price via `CustomBagPricingService` and persists into a dedicated `CustomBagRequest` lifecycle (`SUBMITTED → REVIEWING → APPROVED → COMPLETED`).
- Evidence: commit 4e4726f "feat: add customer storefront and custom bag requests", files src/main/java/com/inventory/inventorymanagement/service/CustomBagPricingService.java, src/main/java/com/inventory/inventorymanagement/service/impl/CustomBagRequestServiceImpl.java, frontend/src/features/custom-bag/customBagPricing.ts

## D7. Zero-install cross-device camera barcode relay
- Problem: How to enable store staff to scan physical product barcodes using a smartphone camera directly into an active desktop POS form without installing native mobile apps, connecting USB cables, or sending data to cloud servers.
- Given: Desktop cashier terminal, smartphone with mobile browser, and a local area network (LAN).
- Constraints, in order:
  1. Modern mobile browsers block camera access (`window.isSecureContext`) when connecting over unencrypted HTTP to local IP addresses -> breaks: hosting local development servers over plain HTTP.
  2. Routing video streams or barcode scans through external cloud relays introduces internet latency, leaks internal product identifiers, and fails during offline store operation -> breaks: third-party cloud-based WebRTC or WebSocket relays.
  3. Scans sent from a phone must route specifically to the intended active form on the cashier's PC and must not double-increment quantities on network retries -> breaks: unauthenticated broadcast or non-idempotent scan push.
- Decision: Local trusted HTTPS pairing with ephemeral in-memory relay, using a local development CA (`mkcert`) for HTTPS camera permissions and an in-memory session handshake with idempotent scan UUIDs and target form tags.
- Options:
  1. Native mobile companion app: direct hardware access, but requires app store distribution, installation, and platform-specific codebases.
  2. Cloud relay service: easy cross-device connectivity, but requires continuous internet connectivity and exposes store operations to external dependencies.
  3. Local trusted HTTPS with in-memory session relay: PC generates a pairing QR code with a local HTTPS URL; phone pairs over Wi-Fi, captures barcodes with HTML5 camera APIs, and relays scans to the cashier's active session without persistent database writes.
- Evidence: commit 245f2e1 "added qr scanner feature and made some theme chnages", files src/main/java/com/inventory/inventorymanagement/service/PhoneScannerService.java, src/main/java/com/inventory/inventorymanagement/controller/PhoneScannerController.java, frontend/src/features/scanner/PhoneScannerModal.tsx
