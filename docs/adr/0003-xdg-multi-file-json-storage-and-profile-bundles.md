# XDG multi-file JSON storage and self-contained Profile Bundles

Host-side configuration lives under a single `$XDG_CONFIG_HOME/openhailstorm/` directory split into `state.json`, `macros.json`, and `profiles/<uuid>.json`, all serialized as versioned (`schema_version: 1`), pretty-printed JSON with semantic **Physical Key** slugs and sparse **Layer**/**Per-Key Map** overrides, and written atomically via temp-file rename. Cross-machine sharing uses the same JSON schema wrapped in a single-**Profile** **Profile Bundle** (`.openhailstorm.json`) validated all-or-nothing and merged non-destructively with content-aware **Macro** deduplication.

## Considered Options

- **Split `$XDG_CONFIG_HOME` + `$XDG_DATA_HOME`**: Follows stricter XDG config/data separation, but splits one user's keyboard configuration across two trees and complicates dotfile/git backups.
- **TOML or hybrid TOML/JSON**: Ergonomic for flat key/value app preferences, but noisy for nested tagged-union **Key Bindings**, 69-key **Per-Key Maps**, and up to 62-event **Macro** arrays, and forces maintaining two parsers between local storage and exports.
- **Single monolithic `store.json` or SQLite**: Simplifies cross-entity transactions, but produces noisy diffs (or binary files) and lets a single corrupt write affect every **Profile** and the **Macro Library**.
- **Dense 69-key maps keyed by raw matrix `pos` (`22..=126`)**: Closer to wire packets, but opaque to read/diff and brittle if factory default `0x18` key tables are refined after hardware verification.
- **Overwrite-on-import or always-duplicate Macros**: Simpler import logic, but either risks clobbering local **Macros** or clutters the **Macro Library** on round-trip imports.

## Consequences

- **Resilient local storage**: Each file upgrades from older versions with a `.v<N>.bak` backup, newer unsupported `schema_version` files are never clobbered, corrupt JSON files are quarantined as `.corrupt.<timestamp>` with a warning banner, and dangling references recover gracefully.
- **Self-describing, strict imports**: Every **Profile Bundle** carries `schema_version`, `kind: "profile"` (extensible for future bundle kinds), and `hardware_id: "4a4c:e987"`, rejecting unknown fields or hardware-limit violations cleanly without touching disk.
- **Clean round-trip sharing**: Importing always mints a new local **Profile** UUID (auto-suffixing colliding names) and reuses an existing **Macro** only when both ID and content (**Playback Mode** + **Macro Events**) match; otherwise it mints a new **Macro** UUID and rewrites references in the imported **Profile**.
