# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Small pharmacy staff using one store's Windows desktop to handle checkout and day-to-day store operations. The application supports role-specific workflows for administrators, managers, cashiers, and accountants.

## Product Purpose

Pharmacy POS supports daily pharmacy operations in one place: sales checkout, inventory and expiry handling, purchasing, customer and supplier accounts, cash management, and reporting. Success means staff can record and review these operations reliably in the local store database.

## Positioning

A local, single-store pharmacy operations system that combines keyboard-first point of sale with inventory and store administration in a Windows desktop application.

## Operating Context

- Used on a Windows PC with keyboard and mouse; the documented minimum window size is 1024 × 600.
- Delivered as a Windows desktop application using Tauri, Vue, and a WebView; no mobile app is configured.
- Cashiers use barcode scanners that type into the focused search field and send Enter (keyboard-wedge input); device compatibility still needs physical verification.
- Receipts, invoices, and product labels use Windows/WebView printing; actual printer alignment and output still need physical verification.
- The app stores its SQLite database on the local machine and has no cloud synchronization or multi-location support.
- English, Urdu, and mixed language modes are available. Urdu translation is partial.

## Capabilities and Constraints

- Supports POS sales, inventory and batch tracking with FEFO, purchasing and receiving, returns, customer credit, supplier and bank ledgers, cash drawer shifts, expenses, reports, backups, and restore.
- Provides administrator, manager, cashier, and accountant role-specific access, audit history, and a five-minute inactivity lock.
- Tax rate, expiry warning period, receipt details, and other operational settings are configurable. The legally correct tax treatment and rate for a specific pharmacy are not established by the project.
- FBR support is a sandbox validation spike; production invoice posting is not implemented.
- The project is a version 0.1.0 release candidate. Signed-in desktop workflows, clean-machine installation, and physical printer/scanner behavior have not completed the documented release checks. Do not treat implemented features as proof of release acceptance.
- No mobile application, remote API service, cloud sync, or multi-location workflow is present.
- Pharmacy-specific policies such as tax treatment, expiry thresholds, and the preferred inactivity timeout require operator confirmation.

## Brand Commitments

- Product name: Pharmacy POS.

## Evidence on Hand

- Product source and workflow documentation are present in `src/`, `src-tauri/`, `README.md`, and `PHARMACY_OPERATIONS.md`.
- Release readiness and outstanding manual checks are documented in `RELEASE_GATE_STATUS.md`, `NEXT_STEPS_CHECKLIST.md`, and `OPEN_QUESTIONS.md`.
- The application starts with an empty database; no real pharmacy catalog, customer testimonials, or production compliance evidence is supplied. Do not invent these.

## Product Principles

- Keep checkout and routine store work usable with keyboard and barcode-scanner input.
- Keep sales, stock, and financial records consistent and reviewable.
- Make stock expiry, role permissions, and approval-sensitive actions clear to staff.
- Preserve local operation and make backup and recovery part of store operations.
- Represent release and compliance status accurately; implemented code is not operational verification.

## Accessibility & Inclusion

- Support keyboard navigation and shortcuts as a core operating method, alongside mouse use.
- Support English, Urdu, and mixed language modes; complete translation coverage remains an open limitation.
- Keep core desktop workflows usable at the documented 1024 × 600 minimum window size.
