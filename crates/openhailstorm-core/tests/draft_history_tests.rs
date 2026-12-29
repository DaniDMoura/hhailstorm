use openhailstorm_core::domain::{
    Draft, DraftHistory, KeyBinding, Layer, LightingEffect, MAX_DRAFT_HISTORY, Profile, RgbColor,
};
use openhailstorm_core::matrix::PhysicalKey;
use uuid::Uuid;

#[test]
fn draft_history_undo_redo_covers_lighting_per_key_and_key_bindings_and_clears_redo_on_branch() {
    let mut draft = Draft::new(Profile::factory_default("Padrão"));
    let mut history = DraftHistory::new();
    assert!(!history.can_undo());
    assert!(!history.can_redo());

    // Edit 1: Lighting effect
    history.record_before_edit(draft.snapshot());
    draft.working_mut().lighting.effect = LightingEffect::Neon;

    // Edit 2: Per-Key Map
    history.record_before_edit(draft.snapshot());
    draft.working_mut().lighting.effect = LightingEffect::Custom;
    draft
        .working_mut()
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0x38, 0xBD, 0xF8));

    // Edit 3: Key Binding
    history.record_before_edit(draft.snapshot());
    draft
        .working_mut()
        .layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();

    assert_eq!(history.undo_len(), 3);
    assert_eq!(history.redo_len(), 0);

    // Undo Edit 3 -> Key Binding reverted
    let prev = history.undo(draft.snapshot()).unwrap();
    draft.apply_snapshot(prev);
    assert_eq!(
        draft
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Default
    );
    assert_eq!(
        draft.working().lighting.per_key.get(PhysicalKey::W),
        Some(RgbColor::new(0x38, 0xBD, 0xF8))
    );

    // Undo Edit 2 -> Per-Key Map reverted
    let prev = history.undo(draft.snapshot()).unwrap();
    draft.apply_snapshot(prev);
    assert_eq!(draft.working().lighting.effect, LightingEffect::Neon);
    assert!(draft.working().lighting.per_key.is_empty());

    // Redo Edit 2 -> Per-Key Map restored
    let next = history.redo(draft.snapshot()).unwrap();
    draft.apply_snapshot(next);
    assert_eq!(draft.working().lighting.effect, LightingEffect::Custom);
    assert_eq!(
        draft.working().lighting.per_key.get(PhysicalKey::W),
        Some(RgbColor::new(0x38, 0xBD, 0xF8))
    );
    assert_eq!(history.redo_len(), 1);

    // New edit invalidates redo stack
    history.record_before_edit(draft.snapshot());
    draft.set_brightness(4);
    assert!(!history.can_redo());
    assert_eq!(history.redo_len(), 0);

    // Clear resets both stacks
    history.clear();
    assert!(!history.can_undo());
    assert!(!history.can_redo());
}

#[test]
fn draft_history_enforces_50_step_cap_and_evicts_oldest() {
    assert_eq!(MAX_DRAFT_HISTORY, 50);
    let mut draft = Draft::new(Profile::factory_default("Padrão"));
    let mut history = DraftHistory::new();

    // Perform 55 distinct edits (each sets a distinct color on PhysicalKey::W)
    for step in 1..=55u8 {
        history.record_before_edit(draft.snapshot());
        draft
            .working_mut()
            .lighting
            .per_key
            .set(PhysicalKey::W, RgbColor::new(step, 0, 0));
    }

    assert_eq!(history.undo_len(), 50);

    // Undo all 50 retained snapshots -> oldest retained state is step 5 (not initial empty map)
    let mut undone = 0;
    while let Some(prev) = history.undo(draft.snapshot()) {
        draft.apply_snapshot(prev);
        undone += 1;
    }
    assert_eq!(undone, 50);
    assert_eq!(
        draft.working().lighting.per_key.get(PhysicalKey::W),
        Some(RgbColor::new(5, 0, 0))
    );
    assert_eq!(history.redo_len(), 50);

    // Redo all 50 snapshots -> back at step 55
    let mut redone = 0;
    while let Some(next) = history.redo(draft.snapshot()) {
        draft.apply_snapshot(next);
        redone += 1;
    }
    assert_eq!(redone, 50);
    assert_eq!(
        draft.working().lighting.per_key.get(PhysicalKey::W),
        Some(RgbColor::new(55, 0, 0))
    );
}

#[test]
fn draft_rename_everywhere_and_history_macro_cleanup_preserve_invariants() {
    let mut draft = Draft::new(Profile::factory_default("Padrão"));
    let mut history = DraftHistory::new();
    let macro_id = Uuid::new_v4();

    // Bind a Macro, record snapshot, then change binding so snapshot holds the Macro ref
    draft
        .working_mut()
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro { macro_id },
        )
        .unwrap();
    history.record_before_edit(draft.snapshot());
    draft
        .working_mut()
        .layers
        .set_binding(Layer::Base, PhysicalKey::PgUp, KeyBinding::Disabled)
        .unwrap();

    // Rename does not affect dirty state or get reverted by Undo
    assert!(draft.is_dirty());
    draft.rename_everywhere("Renomeado");
    assert_eq!(draft.saved().name, "Renomeado");
    assert_eq!(draft.working().name, "Renomeado");
    assert!(draft.is_dirty());

    // Deleting the Macro cleans snapshots so Undo cannot resurrect a dangling macro_id
    history.remove_macro_references(macro_id);
    let prev = history.undo(draft.snapshot()).unwrap();
    draft.apply_snapshot(prev);
    assert_eq!(draft.working().name, "Renomeado");
    assert_eq!(
        draft
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Default
    );
}
