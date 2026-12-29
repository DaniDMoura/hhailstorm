# Open Hailstorm

Host-side desktop configuration domain of Open Hailstorm for the Husky Hailstorm 65% ABNT2 mechanical keyboard, modeling host-stored profiles, lighting, key bindings, macros, and hardware synchronization.

## Hardware & Sync

**Keyboard**:
The physical Husky Hailstorm 65% ABNT2 device and its single active onboard configuration bank.
_Avoid_: Device, board, hardware slot

**Physical Key**:
One of the 69 discrete keys on the **Keyboard**'s ABNT2 layout, each with an immutable factory identity.
_Avoid_: Switch, matrix slot, keycode

**Apply**:
The explicit save and full transfer of a **Profile** from the host to the **Keyboard**, overwriting its onboard **Lighting**, both **Layers**, and all **Macro Slots**.
_Avoid_: Flash, push, upload, commit

**Live Preview**:
Immediate, temporary transmission of **Lighting** edits to a connected **Keyboard** without performing a full **Apply**; reverted on **Draft** discard.
_Avoid_: Auto-apply, instant sync

**Sync State**:
The relationship between the active **Profile** on the host and the **Keyboard**'s onboard memory: Disconnected, Unknown, Out of Sync, or Synced.
_Avoid_: Connection state, dirty flag, hardware status

**Factory Reset**:
A host-initiated **Apply** of the **Keyboard**'s verified default **Lighting**, factory **Key Bindings** across both **Layers**, and empty **Macro Slots**.
_Avoid_: Hardware reset, wipe, clear device

## Profiles & Lighting

**Profile**:
A named host-side configuration bundling **Lighting**, **Base Layer** and **FN Layer** **Key Bindings**, and references to **Macros** from the **Macro Library**.
_Avoid_: Preset, config, onboard profile

**Draft**:
The in-memory working copy of the active **Profile** holding unsaved edits until explicitly saved, discarded, or persisted as part of **Apply**.
_Avoid_: Dirty buffer, staging state, temp profile

**Profile Bundle**:
A self-contained export file containing a **Profile** and all **Macros** it references, used to share configurations across machines without overwriting existing **Profiles** or **Macros**.
_Avoid_: Preset file, backup, profile dump

**Lighting**:
The visual illumination configuration of a **Profile**, consisting of a **Lighting Effect**, brightness, animation speed, color mode, and one **Per-Key Map**.
_Avoid_: Backlight, RGB config

**Lighting Effect**:
One of the 15 firmware-supported illumination modes for the **Keyboard**, including animated effects, static color, and Custom per-key illumination.
_Avoid_: LED mode, animation, pattern

**Per-Key Map**:
A **Profile**'s single assignment of an individual RGB color to each **Physical Key**, displayed when the **Lighting Effect** is Custom.
_Avoid_: Custom lighting slot, LED matrix, color map

## Layers & Key Bindings

**Layer**:
A complete mapping of all 69 **Physical Keys** to **Key Bindings** active under a given modifier state on the **Keyboard**.
_Avoid_: Keymap, layout, bank

**Base Layer**:
The primary **Layer** active during normal typing on the **Keyboard**.
_Avoid_: Layer 0, default layer, main layer

**FN Layer**:
The secondary **Layer** active while holding any **Physical Key** bound to Fn on the **Keyboard**.
_Avoid_: Layer 2, function layer, Magic Fn

**Key Binding**:
The assigned action for a **Physical Key** on a **Layer**: factory default, standard key, key combo, Fn, media key, mouse action, **Macro** trigger, or disabled.
_Avoid_: Remap, binding slot, override

## Macros

**Macro Library**:
The shared host-side collection of named **Macros** available for reference by any **Profile**.
_Avoid_: Macro store, macro bank

**Macro**:
A named sequence of up to 62 **Macro Events** paired with a **Playback Mode**, stored in the **Macro Library** and triggered by a **Key Binding**.
_Avoid_: Script, recording, sequence

**Macro Event**:
A single keyboard key or primary mouse button press or release followed by a post-event delay.
_Avoid_: Step, action, keystroke

**Playback Mode**:
The repetition rule governing how a **Macro** executes when triggered: play once, repeat a fixed count, toggle on/off, or loop while held.
_Avoid_: Loop mode, trigger mode

**Macro Slot**:
One of the 10 onboard storage positions on the **Keyboard** allocated during **Apply** to hold active **Macros** referenced by a **Profile**.
_Avoid_: Macro index, hardware macro
