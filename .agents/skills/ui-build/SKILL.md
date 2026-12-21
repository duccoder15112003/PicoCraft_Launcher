---
name: ui-build
description: Rules and architecture guidelines for building the PicoCraft Launcher UI in crates/ui using Slint with low idle RAM, clean view-model boundaries, accessible keyboard navigation, Vietnamese i18n separation, and compliant minimalist assets.
---

# PicoCraft UI Build Guidelines

Follow these rules whenever designing, modifying, or reviewing Slint components and UI adapters in `crates/ui`.

## 1. Architecture & Rendering
- **Crate boundary**: All Slint `.slint` views, reusable widgets, design tokens, and thin UI adapters live in `crates/ui`.
- **Software renderer first**: Configure Slint with `renderer-software` + `backend-winit` as the primary target to keep idle RAM strictly `< 30 MB` and avoid heavyweight GPU context overhead.
- **Zero business logic in UI**: `crates/ui` must contain no networking, filesystem orchestration, authentication logic, or Minecraft launch logic.
- **View-model / adapter interface**: State and user actions flow strictly across clean view-model structs and Slint callbacks/properties between `crates/ui` and backend crates (`core`, `auth`, `modrinth`).

## 2. Design System & Reusable Components
- **Design tokens**: Define shared tokens for colors, typography sizes/weights, radii, and spacing on a strict **4px / 8px scale** (`4px`, `8px`, `12px`, `16px`, `24px`, `32px`). Never scatter ad-hoc hex colors or arbitrary pixel offsets across views.
- **Reusable primitives**: Build shared, composable Slint components (buttons, text inputs, cards, list rows, modals/dialogs, status badges, progress bars) before creating screen-specific layouts.
- **Visual discipline**: Keep one clear primary action per screen. Use size, weight, and spacing for hierarchy rather than decorative gradients, gratuitous animations, or uniform card shadows.

## 3. Required UI States
Every data-driven view (instances, Modrinth search/details, accounts, download queue, settings) MUST explicitly implement:
- **Loading**: Skeleton placeholder or clear non-blocking progress indicator.
- **Error**: Clear explanation of what failed, actionable recovery guidance, and a **Retry** action.
- **Empty**: Helpful message explaining why no items are shown plus a primary CTA (e.g., create instance, clear filters, sign in).
- **Success / Populated**: Clean, scannable layout.

Every interactive control MUST implement:
- Distinct `hover`, `focus`, `active`, and `disabled` states.
- Disabled/pending state while an async action is in flight to prevent duplicate submissions.
- Confirmation dialog before destructive actions (e.g., deleting an instance, removing an account, uninstalling content).

## 4. Keyboard Navigation & Accessibility
- **Full keyboard support**:
  - `Tab` / `Shift+Tab` traverses all interactive controls in logical order.
  - `Enter` / `Space` activates focused buttons, toggles, and selectable items.
  - `ArrowUp` / `ArrowDown` (and `ArrowLeft` / `ArrowRight` where appropriate) navigates lists, sidebar items, and tabs.
  - `Esc` closes open modals, popovers, and dialogs and restores focus to the triggering control.
- **Visible focus ring**: Every focusable element must render an unmistakable focus indicator when keyboard-focused.
- **Contrast & sizing**: Maintain readable text/UI contrast and comfortable interactive hit targets; never rely on color alone to convey status.

## 5. Localization (`i18n`)
- **Separated Vietnamese strings**: Keep all Vietnamese UI labels, tooltips, empty/error copy, and button text in a dedicated localization/strings file (`i18n`), never hardcoded inline inside `.slint` layout components.
- **Future translation readiness**: Reference string keys consistently so additional languages can be added without modifying layout logic.

## 6. Assets & Legal Compliance
- **Minimalist assets only**: Use self-made or verified open-licensed minimalist Minecraft-inspired pixel/vector assets.
- **Low-RAM optimization**: Downscale and compress all image/icon assets to exact display dimensions; avoid oversized textures or uncompressed sprites.
- **Asset inventory**: Document every bundled asset (filename, author/source, license, dimensions, purpose) in `ASSETS.md`.
- **Trademark & affiliation**: Strictly **no** official Mojang or Microsoft logos, icons, or trademarks. Display an explicit non-affiliation notice in the launcher (e.g., About/Settings footer).
