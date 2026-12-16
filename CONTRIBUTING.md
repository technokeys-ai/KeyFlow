# Contributing to KeyFlow

Thank you for your interest in contributing to **KeyFlow — Crafted by TechnoKeys**!

## License Notice
KeyFlow is distributed under the **KeyFlow Source-Available License** (see [LICENSE](LICENSE)). Before distributing or publishing any fork or modified version, please notify **TechnoKeys** via GitHub or email.

## Development Setup
1. Install [Rust](https://rustup.rs/) (1.80+) and [Node.js](https://nodejs.org/) (20+).
2. Install frontend dependencies:
   ```bash
   npm install
   ```
3. Run core engine tests:
   ```bash
   cargo test -p keyflow-core
   ```
4. Run the desktop app in dev mode:
   ```bash
   npm run tauri dev
   ```

## Adding or Improving a Language
KeyFlow supports 25+ languages (including full RTL) in `src/i18n/translations.ts`:
1. Add or update the language entry in `src/i18n/translations.ts`.
2. Ensure RTL languages are listed in `RTL_LANGUAGES`.
3. Open a Pull Request!

## Submitting Pull Requests
- Keep commits focused and descriptive.
- Verify `npm run build`, `cargo check`, and `cargo test -p keyflow-core` pass with zero warnings before submitting.
