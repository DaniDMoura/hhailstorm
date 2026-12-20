# Host-owned profiles, shared macro library, and full-profile apply

Because the Husky Hailstorm wire protocol is strictly write-only with a single active onboard configuration bank, **Profiles** are owned solely on the host, **Macros** live in a shared host-side **Macro Library** referenced by ID, and **Apply** always persists the active **Draft** and writes the complete **Profile** (**Lighting**, both **Layers**, all active **Macro Slots**, and empty-slot cleanup) to the **Keyboard**.

## Considered Options

- **Profile-owned macros**: Simpler export, but forces duplicating common macros across profiles and prevents editing a macro in one place.
- **Partial / diffed hardware writes**: Faster for single-key tweaks, but unsafe against a write-only **Keyboard** where host assumptions can drift from onboard state (and `0x18` keymaps are tightly coupled to dynamic `0x19` **Macro Slot** assignment).
- **Auto-save and auto-apply on every edit**: Fewer clicks, but removes safe experimentation/discard, risks slow (~1–2s) non-atomic keymap writes mid-edit, and complicates offline editing.

## Consequences

- **Self-contained exports**: Exporting a **Profile** bundles its referenced **Macros** so importing on another machine merges them into the target **Macro Library** without breaking references or overwriting existing **Macros**.
- **Explicit sync model**: The host tracks a 4-state **Sync State** (`Disconnected`, `Unknown`, `OutOfSync`, `Synced`) and never auto-overwrites the **Keyboard** on hotplug; only **Live Preview** sends standalone **Lighting** packets (reverted on **Draft** discard).
- **Software-driven Factory Reset**: With no verified hardware reset opcode, **Factory Reset** applies a verified factory baseline (**Lighting**, all 69 factory **Key Bindings** across both **Layers**, and cleared **Macro Slots**).
