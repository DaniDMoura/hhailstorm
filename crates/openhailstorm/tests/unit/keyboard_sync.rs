use openhailstorm::keyboard_sync::{
    ApplyStrategy, DiscardRevert, FailedHardwareBanner, FailedHardwareOp, HardwareEventOutcome,
    KeyboardSync, StatusPillKind, status_pill,
};
use openhailstorm_core::domain::{
    KeyBinding, Layer, LightingEffect, Macro, MacroEvent, MacroLibrary, PlaybackMode, Profile,
    RgbColor, SyncState,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::protocol::{EffectsCapabilities, FirmwareInfo};
use openhailstorm_hid::transport::{DeviceInfo, HardwareConnection, UdevDiagnostic};
use openhailstorm_hid::worker::{HardwareCommand, HardwareEvent, PreviewMode};
use uuid::Uuid;

fn sample_macro(name: &str, delay_ms: u16) -> Macro {
    Macro {
        id: Uuid::new_v4(),
        name: name.to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x04, true, delay_ms),
            MacroEvent::key(0x04, false, delay_ms),
        ],
    }
}

fn connected_info(path: &str) -> HardwareConnection {
    HardwareConnection::Connected(DeviceInfo {
        path: path.to_string(),
        firmware: FirmwareInfo {
            raw_csv: "WM32W5152,01,KB,EZ,MK69_JLRGB,1.04".to_string(),
            model: "MK69_JLRGB".to_string(),
            version: Some("1.04".to_string()),
        },
        capabilities: EffectsCapabilities {
            effects: Vec::new(),
            raw_effect_ids: Vec::new(),
            speed_steps: 5,
            bright_steps: 5,
        },
    })
}

#[test]
fn status_pill_enforces_strict_five_state_precedence() {
    assert_eq!(
        status_pill(&HardwareConnection::Disconnected, SyncState::Synced),
        StatusPillKind::Disconnected
    );
    assert_eq!(
        status_pill(
            &HardwareConnection::PermissionDenied(UdevDiagnostic::new("/dev/hidraw6")),
            SyncState::Synced
        ),
        StatusPillKind::PermissionDenied
    );
    let connected = connected_info("/dev/hidraw6");
    assert_eq!(
        status_pill(&connected, SyncState::Disconnected),
        StatusPillKind::Disconnected
    );
    assert_eq!(
        status_pill(&connected, SyncState::Unknown),
        StatusPillKind::Unknown
    );
    assert_eq!(
        status_pill(&connected, SyncState::OutOfSync),
        StatusPillKind::OutOfSync
    );
    assert_eq!(
        status_pill(&connected, SyncState::Synced),
        StatusPillKind::Synced
    );
}

#[test]
fn sync_state_lifecycle_transitions_and_unsolicited_apply_fallback() {
    let profile = Profile::factory_default("Main");
    let macros = MacroLibrary::default();
    let mut sync = KeyboardSync::new();

    // Starts Disconnected
    assert_eq!(sync.connection(), &HardwareConnection::Disconnected);
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Disconnected);
    assert_eq!(
        sync.status_pill(&profile, &macros),
        StatusPillKind::Disconnected
    );

    // Connecting transitions to Unknown (never claims Synced on write-only Keyboard)
    let connected = connected_info("/dev/hidraw6");
    let outcome = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected.clone()),
        &profile,
        &macros,
    );
    assert_eq!(
        outcome,
        HardwareEventOutcome {
            clear_udev_copied: true,
            ..Default::default()
        }
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Unknown);
    assert_eq!(sync.status_pill(&profile, &macros), StatusPillKind::Unknown);

    // Unsolicited ApplySucceeded falls back to current working Profile + Macro Library
    let outcome = sync.on_hardware_event(HardwareEvent::ApplySucceeded, &profile, &macros);
    assert_eq!(
        outcome,
        HardwareEventOutcome {
            record_applied_profile: Some(profile.id),
            ..Default::default()
        }
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Synced);
    assert_eq!(sync.status_pill(&profile, &macros), StatusPillKind::Synced);

    // Disconnect clears onboard state and emits modal/close outcomes
    let outcome = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected),
        &profile,
        &macros,
    );
    assert_eq!(
        outcome,
        HardwareEventOutcome {
            clear_udev_copied: true,
            dismiss_direct_hardware_modals: true,
            complete_pending_close: true,
            ..Default::default()
        }
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Disconnected);

    // Reconnect enters Unknown again (previous session Synced is gone)
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected.clone()),
        &profile,
        &macros,
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Unknown);

    // PermissionDenied preserves udev copied flag and signals modal/close cleanup
    let denied = HardwareConnection::PermissionDenied(UdevDiagnostic::new("/dev/hidraw6"));
    let outcome =
        sync.on_hardware_event(HardwareEvent::ConnectionChanged(denied), &profile, &macros);
    assert_eq!(
        outcome,
        HardwareEventOutcome {
            clear_udev_copied: false,
            dismiss_direct_hardware_modals: true,
            complete_pending_close: true,
            ..Default::default()
        }
    );
    assert_eq!(
        sync.status_pill(&profile, &macros),
        StatusPillKind::PermissionDenied
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Disconnected);

    // Reconnect after PermissionDenied clears udev copied flag and re-enters Unknown
    let mut alt = profile.clone();
    alt.lighting.effect = LightingEffect::Neon;
    let outcome =
        sync.on_hardware_event(HardwareEvent::ConnectionChanged(connected), &alt, &macros);
    assert!(outcome.clear_udev_copied);
    assert_eq!(sync.sync_state(&alt, &macros), SyncState::Unknown);
}

#[test]
fn derived_sync_state_tracks_edits_reverts_macros_and_synced_profile_id() {
    let referenced = sample_macro("Ref", 10);
    let unreferenced = sample_macro("Unused", 10);
    let mut macros = MacroLibrary::default();
    macros.insert(referenced.clone());
    macros.insert(unreferenced.clone());

    let mut applied = Profile::factory_default("Main");
    applied
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::A,
            KeyBinding::Macro {
                macro_id: referenced.id,
            },
        )
        .unwrap();

    let mut other = Profile::factory_default("Gaming");
    other.lighting.effect = LightingEffect::Aurora;

    let mut sync = KeyboardSync::new();
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected_info("/dev/hidraw6")),
        &applied,
        &macros,
    );
    let _ = sync.on_hardware_event(HardwareEvent::ApplySucceeded, &applied, &macros);

    let stored = vec![applied.clone(), other.clone()];
    assert_eq!(sync.sync_state(&applied, &macros), SyncState::Synced);
    assert_eq!(
        sync.synced_profile_id(&applied, &stored, &macros),
        Some(applied.id)
    );

    // Rename alone does not affect onboard Sync State
    let mut renamed = applied.clone();
    renamed.name = "Renamed Main".to_string();
    assert_eq!(sync.sync_state(&renamed, &macros), SyncState::Synced);
    assert_eq!(
        sync.synced_profile_id(&renamed, &stored, &macros),
        Some(applied.id)
    );

    // Lighting edit -> OutOfSync, and dirty active Draft is never falsely highlighted
    let mut dirty_lighting = applied.clone();
    dirty_lighting.lighting.effect = LightingEffect::Neon;
    assert_eq!(
        sync.sync_state(&dirty_lighting, &macros),
        SyncState::OutOfSync
    );
    assert_eq!(
        sync.synced_profile_id(&dirty_lighting, &stored, &macros),
        None
    );

    // Switching active to another clean Profile highlights the applied stored Profile
    assert_eq!(sync.sync_state(&other, &macros), SyncState::OutOfSync);
    assert_eq!(
        sync.synced_profile_id(&other, &stored, &macros),
        Some(applied.id)
    );

    // Per-Key Map edit -> OutOfSync; reverting restores Synced
    let mut dirty_per_key = applied.clone();
    dirty_per_key
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0xFF, 0x00, 0x80));
    assert_eq!(
        sync.sync_state(&dirty_per_key, &macros),
        SyncState::OutOfSync
    );
    assert_eq!(
        sync.synced_profile_id(&dirty_per_key, &stored, &macros),
        None
    );
    dirty_per_key
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::BLACK);
    assert_eq!(sync.sync_state(&dirty_per_key, &macros), SyncState::Synced);

    // Base Layer edit -> OutOfSync; reverting restores Synced
    let mut dirty_base = applied.clone();
    dirty_base
        .layers
        .set_binding(Layer::Base, PhysicalKey::B, KeyBinding::Disabled)
        .unwrap();
    assert_eq!(sync.sync_state(&dirty_base, &macros), SyncState::OutOfSync);
    assert_eq!(sync.synced_profile_id(&dirty_base, &stored, &macros), None);
    dirty_base
        .layers
        .set_binding(Layer::Base, PhysicalKey::B, KeyBinding::Default)
        .unwrap();
    assert_eq!(sync.sync_state(&dirty_base, &macros), SyncState::Synced);

    // FN Layer edit -> OutOfSync; reverting restores Synced
    let mut dirty_fn = applied.clone();
    dirty_fn
        .layers
        .set_binding(Layer::Fn, PhysicalKey::C, KeyBinding::Disabled)
        .unwrap();
    assert_eq!(sync.sync_state(&dirty_fn, &macros), SyncState::OutOfSync);
    dirty_fn
        .layers
        .set_binding(Layer::Fn, PhysicalKey::C, KeyBinding::Default)
        .unwrap();
    assert_eq!(sync.sync_state(&dirty_fn, &macros), SyncState::Synced);

    // Editing an UNREFERENCED Macro leaves the applied Profile Synced
    let mut macros_unused_edited = macros.clone();
    let mut unused_mod = unreferenced.clone();
    unused_mod.events[0].delay_ms = 50;
    macros_unused_edited.insert(unused_mod);
    assert_eq!(
        sync.sync_state(&applied, &macros_unused_edited),
        SyncState::Synced
    );
    assert_eq!(
        sync.synced_profile_id(&applied, &stored, &macros_unused_edited),
        Some(applied.id)
    );

    // Editing a REFERENCED Macro flips Sync State to OutOfSync and clears synced_profile_id
    let mut macros_ref_edited = macros.clone();
    let mut ref_mod = referenced.clone();
    ref_mod.events[0].delay_ms = 50;
    macros_ref_edited.insert(ref_mod);
    assert_eq!(
        sync.sync_state(&applied, &macros_ref_edited),
        SyncState::OutOfSync
    );
    assert_eq!(
        sync.synced_profile_id(&applied, &stored, &macros_ref_edited),
        None
    );

    // Reverting referenced Macro restores Synced
    assert_eq!(sync.sync_state(&applied, &macros), SyncState::Synced);
    assert_eq!(
        sync.synced_profile_id(&applied, &stored, &macros),
        Some(applied.id)
    );
}

#[test]
fn apply_and_factory_reset_are_mutually_exclusive_and_reset_sets_out_of_sync() {
    let profile = Profile::factory_default("Main");
    let macros = MacroLibrary::default();
    let stored = vec![profile.clone()];
    let mut sync = KeyboardSync::new();

    // Disconnected: Direct disallowed, Retry allowed (so worker can reprobe)
    assert!(!sync.is_busy());
    assert!(!sync.can_start(ApplyStrategy::Direct));
    assert!(sync.can_start(ApplyStrategy::Retry));
    assert_eq!(
        sync.begin_apply(ApplyStrategy::Direct, profile.clone(), macros.clone()),
        None
    );
    assert_eq!(sync.begin_factory_reset(ApplyStrategy::Direct), None);

    // Connect
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected_info("/dev/hidraw6")),
        &profile,
        &macros,
    );
    assert!(sync.can_start(ApplyStrategy::Direct));

    // Begin Apply locks out Factory Reset and duplicate Apply
    let cmd = sync.begin_apply(ApplyStrategy::Direct, profile.clone(), macros.clone());
    assert_eq!(
        cmd,
        Some(HardwareCommand::ApplyProfile {
            profile: profile.clone(),
            macros: macros.clone(),
        })
    );
    assert!(sync.is_busy());
    assert!(sync.is_applying());
    assert!(!sync.is_factory_resetting());
    assert!(!sync.can_start(ApplyStrategy::Direct));
    assert!(!sync.can_start(ApplyStrategy::Retry));
    assert_eq!(
        sync.begin_apply(ApplyStrategy::Retry, profile.clone(), macros.clone()),
        None
    );
    assert_eq!(sync.begin_factory_reset(ApplyStrategy::Direct), None);
    assert_eq!(sync.begin_factory_reset(ApplyStrategy::Retry), None);

    // ApplyStarted keeps existing snapshot and requests transient UI reset
    let started = sync.on_hardware_event(HardwareEvent::ApplyStarted, &profile, &macros);
    assert_eq!(
        started,
        HardwareEventOutcome {
            reset_transient_ui: true,
            ..Default::default()
        }
    );

    // ApplySucceeded records the exact snapshot captured by begin_apply (not a mutated fallback)
    let mut mutated_fallback = profile.clone();
    mutated_fallback.lighting.effect = LightingEffect::Radar;
    let succeeded =
        sync.on_hardware_event(HardwareEvent::ApplySucceeded, &mutated_fallback, &macros);
    assert_eq!(succeeded.record_applied_profile, Some(profile.id));
    assert!(!sync.is_busy());
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Synced);
    assert_eq!(
        sync.sync_state(&mutated_fallback, &macros),
        SyncState::OutOfSync
    );
    assert_eq!(
        sync.synced_profile_id(&profile, &stored, &macros),
        Some(profile.id)
    );

    // Begin Factory Reset locks out Apply and duplicate Factory Reset
    assert_eq!(
        sync.begin_factory_reset(ApplyStrategy::Direct),
        Some(HardwareCommand::FactoryReset)
    );
    assert!(sync.is_busy());
    assert!(!sync.is_applying());
    assert!(sync.is_factory_resetting());
    assert!(!sync.can_start(ApplyStrategy::Direct));
    assert!(!sync.can_start(ApplyStrategy::Retry));
    assert_eq!(
        sync.begin_apply(ApplyStrategy::Direct, profile.clone(), macros.clone()),
        None
    );
    assert_eq!(
        sync.begin_apply(ApplyStrategy::Retry, profile.clone(), macros.clone()),
        None
    );
    assert_eq!(sync.begin_factory_reset(ApplyStrategy::Retry), None);

    let reset_started =
        sync.on_hardware_event(HardwareEvent::FactoryResetStarted, &profile, &macros);
    assert_eq!(
        reset_started,
        HardwareEventOutcome {
            reset_transient_ui: true,
            ..Default::default()
        }
    );

    // FactoryResetSucceeded transitions to OutOfSync with no synced Profile
    let reset_done =
        sync.on_hardware_event(HardwareEvent::FactoryResetSucceeded, &profile, &macros);
    assert_eq!(reset_done, HardwareEventOutcome::default());
    assert!(!sync.is_busy());
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::OutOfSync);
    assert_eq!(sync.synced_profile_id(&profile, &stored, &macros), None);
}

#[test]
fn live_preview_baseline_revert_cancel_clear_and_cross_profile_divergence() {
    let mut main = Profile::factory_default("Main");
    let mut gaming = Profile::factory_default("Gaming");
    gaming.lighting.effect = LightingEffect::Aurora;
    let macros = MacroLibrary::default();
    let stored = vec![main.clone(), gaming.clone()];

    let mut sync = KeyboardSync::new();

    // Disconnected: preview returns None and discard cancels without waiting for ack
    let mut neon = main.lighting.clone();
    neon.effect = LightingEffect::Neon;
    let mut radar = main.lighting.clone();
    radar.effect = LightingEffect::Radar;
    assert_eq!(
        sync.preview_lighting(&neon, &main.lighting, PreviewMode::Immediate, true),
        None
    );
    assert_eq!(
        sync.revert_preview_on_discard(&main.lighting, true, true),
        DiscardRevert {
            command: HardwareCommand::CancelPreview,
            awaiting_ack: false,
        }
    );

    // Connect and Apply Main (Wave)
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected_info("/dev/hidraw6")),
        &main,
        &macros,
    );
    let _ = sync.begin_apply(ApplyStrategy::Direct, main.clone(), macros.clone());
    let _ = sync.on_hardware_event(HardwareEvent::ApplySucceeded, &main, &macros);
    assert_eq!(sync.sync_state(&main, &macros), SyncState::Synced);

    // Live Preview disabled: sends None and discard cancels only
    assert_eq!(
        sync.preview_lighting(&neon, &main.lighting, PreviewMode::Immediate, false),
        None
    );
    assert_eq!(
        sync.revert_preview_on_discard(&main.lighting, true, false),
        DiscardRevert {
            command: HardwareCommand::CancelPreview,
            awaiting_ack: false,
        }
    );

    // Repeated previews lazily latch initial baseline (Wave) on first edit only
    assert_eq!(
        sync.preview_lighting(&neon, &main.lighting, PreviewMode::Immediate, true),
        Some(HardwareCommand::PreviewLighting {
            lighting: neon.clone(),
            mode: PreviewMode::Immediate,
        })
    );
    assert_eq!(
        sync.preview_lighting(&radar, &main.lighting, PreviewMode::Debounced, true),
        Some(HardwareCommand::PreviewLighting {
            lighting: radar.clone(),
            mode: PreviewMode::Debounced,
        })
    );

    // Discard with lighting_changed reverts to Wave and requests ack wait
    assert_eq!(
        sync.revert_preview_on_discard(&main.lighting, true, true),
        DiscardRevert {
            command: HardwareCommand::PreviewLighting {
                lighting: main.lighting.clone(),
                mode: PreviewMode::Immediate,
            },
            awaiting_ack: true,
        }
    );
    assert_eq!(sync.sync_state(&main, &macros), SyncState::Synced);

    // LivePreviewSent signals pending close completion
    assert_eq!(
        sync.on_hardware_event(HardwareEvent::LivePreviewSent, &main, &macros),
        HardwareEventOutcome {
            complete_pending_close: true,
            ..Default::default()
        }
    );

    // Discard when no prior baseline exists falls back to saved Lighting
    assert_eq!(
        sync.revert_preview_on_discard(&gaming.lighting, true, true),
        DiscardRevert {
            command: HardwareCommand::PreviewLighting {
                lighting: gaming.lighting.clone(),
                mode: PreviewMode::Immediate,
            },
            awaiting_ack: true,
        }
    );
    // Hardware now shows Aurora while Main (Wave) is applied -> Main is OutOfSync
    assert_eq!(sync.sync_state(&main, &macros), SyncState::OutOfSync);
    assert_eq!(sync.synced_profile_id(&main, &stored, &macros), None);

    // Re-apply Main (Wave), then preview on switched Profile (Gaming -> Neon)
    let _ = sync.begin_apply(ApplyStrategy::Direct, main.clone(), macros.clone());
    let _ = sync.on_hardware_event(HardwareEvent::ApplySucceeded, &main, &macros);
    assert_eq!(
        sync.synced_profile_id(&gaming, &stored, &macros),
        Some(main.id)
    );

    assert_eq!(
        sync.preview_lighting(&neon, &gaming.lighting, PreviewMode::Immediate, true),
        Some(HardwareCommand::PreviewLighting {
            lighting: neon.clone(),
            mode: PreviewMode::Immediate,
        })
    );
    // Disabling Live Preview / cancel-only discard must NOT clear onboard lighting divergence
    assert_eq!(
        sync.revert_preview_on_discard(&gaming.lighting, true, false),
        DiscardRevert {
            command: HardwareCommand::CancelPreview,
            awaiting_ack: false,
        }
    );
    assert_eq!(sync.sync_state(&main, &macros), SyncState::OutOfSync);
    assert_eq!(sync.synced_profile_id(&main, &stored, &macros), None);

    // Preview again, then clear_preview_baseline (simulates save/load):
    // subsequent discard reverts to new saved_lighting (Radar), not the old baseline
    assert_eq!(
        sync.preview_lighting(&neon, &gaming.lighting, PreviewMode::Immediate, true),
        Some(HardwareCommand::PreviewLighting {
            lighting: neon.clone(),
            mode: PreviewMode::Immediate,
        })
    );
    sync.clear_preview_baseline();
    main.lighting = radar.clone();
    assert_eq!(
        sync.revert_preview_on_discard(&main.lighting, true, true),
        DiscardRevert {
            command: HardwareCommand::PreviewLighting {
                lighting: radar.clone(),
                mode: PreviewMode::Immediate,
            },
            awaiting_ack: true,
        }
    );

    // Discard with lighting_changed = false cancels only
    assert_eq!(
        sync.revert_preview_on_discard(&main.lighting, false, true),
        DiscardRevert {
            command: HardwareCommand::CancelPreview,
            awaiting_ack: false,
        }
    );

    // Preview is blocked while busy
    assert!(sync.begin_factory_reset(ApplyStrategy::Direct).is_some());
    assert_eq!(
        sync.preview_lighting(&neon, &main.lighting, PreviewMode::Immediate, true),
        None
    );
}

#[test]
fn failure_banners_eacces_suppression_retry_target_and_mid_retry_reprobe() {
    let profile = Profile::factory_default("Main");
    let macros = MacroLibrary::default();
    let mut sync = KeyboardSync::new();

    // Default retry target is ApplyProfile
    assert_eq!(sync.retry_target(), FailedHardwareOp::ApplyProfile);
    assert_eq!(sync.hardware_error(), None);

    // Connect and start Apply, then fail while staying Connected -> Unknown + ApplyProfile banner
    let connected = connected_info("/dev/hidraw6");
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected.clone()),
        &profile,
        &macros,
    );
    let _ = sync.begin_apply(ApplyStrategy::Direct, profile.clone(), macros.clone());
    let outcome = sync.on_hardware_event(
        HardwareEvent::ApplyFailed {
            message: "write timeout".to_string(),
            connection: connected.clone(),
        },
        &profile,
        &macros,
    );
    assert!(outcome.clear_udev_copied);
    assert!(!sync.is_busy());
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Unknown);
    assert_eq!(
        sync.hardware_error(),
        Some(&FailedHardwareBanner {
            op: FailedHardwareOp::ApplyProfile,
            message: "write timeout".to_string(),
        })
    );
    assert_eq!(sync.retry_target(), FailedHardwareOp::ApplyProfile);

    // Dismiss error clears banner without altering connection or Sync State
    sync.dismiss_error();
    assert_eq!(sync.hardware_error(), None);
    assert_eq!(sync.connection(), &connected);
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Unknown);

    // Fail Factory Reset with Disconnected -> Disconnected + FactoryReset banner + Retry allowed
    let _ = sync.begin_factory_reset(ApplyStrategy::Direct);
    let _ = sync.on_hardware_event(
        HardwareEvent::FactoryResetFailed {
            message: "EIO".to_string(),
            connection: HardwareConnection::Disconnected,
        },
        &profile,
        &macros,
    );
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::Disconnected);
    assert_eq!(sync.retry_target(), FailedHardwareOp::FactoryReset);
    assert!(sync.can_start(ApplyStrategy::Retry));

    // Mid-retry Factory Reset preserves FactoryResetting across ConnectionChanged(Connected) reprobe
    assert_eq!(
        sync.begin_factory_reset(ApplyStrategy::Retry),
        Some(HardwareCommand::RetryFactoryReset)
    );
    assert_eq!(sync.hardware_error(), None);
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected.clone()),
        &profile,
        &macros,
    );
    assert!(sync.is_factory_resetting());
    assert!(sync.is_busy());
    let _ = sync.on_hardware_event(HardwareEvent::FactoryResetSucceeded, &profile, &macros);
    assert!(!sync.is_busy());
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::OutOfSync);

    // Mid-retry Apply preserves Applying(Some(snapshot)) across ConnectionChanged(Connected) reprobe
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected),
        &profile,
        &macros,
    );
    let mut snapshot = profile.clone();
    snapshot.lighting.effect = LightingEffect::Neon;
    assert_eq!(
        sync.begin_apply(ApplyStrategy::Retry, snapshot.clone(), macros.clone()),
        Some(HardwareCommand::RetryApplyProfile {
            profile: snapshot.clone(),
            macros: macros.clone(),
        })
    );
    let _ = sync.on_hardware_event(
        HardwareEvent::ConnectionChanged(connected.clone()),
        &profile,
        &macros,
    );
    assert!(sync.is_applying());
    let outcome = sync.on_hardware_event(HardwareEvent::ApplySucceeded, &profile, &macros);
    assert_eq!(outcome.record_applied_profile, Some(snapshot.id));
    assert_eq!(sync.sync_state(&snapshot, &macros), SyncState::Synced);
    assert_eq!(sync.sync_state(&profile, &macros), SyncState::OutOfSync);

    // PermissionDenied on ApplyFailed suppresses duplicate generic failure banner
    let denied = HardwareConnection::PermissionDenied(UdevDiagnostic::new("/dev/hidraw6"));
    let _ = sync.begin_apply(ApplyStrategy::Direct, profile.clone(), macros.clone());
    let outcome = sync.on_hardware_event(
        HardwareEvent::ApplyFailed {
            message: "permission denied".to_string(),
            connection: denied.clone(),
        },
        &profile,
        &macros,
    );
    assert!(!outcome.clear_udev_copied);
    assert_eq!(sync.hardware_error(), None);
    assert_eq!(
        sync.status_pill(&profile, &macros),
        StatusPillKind::PermissionDenied
    );

    // PermissionDenied via ConnectionChanged clears an existing generic failure banner too
    let _ = sync.on_hardware_event(
        HardwareEvent::FactoryResetFailed {
            message: "transient".to_string(),
            connection: HardwareConnection::Disconnected,
        },
        &profile,
        &macros,
    );
    assert!(sync.hardware_error().is_some());
    let outcome =
        sync.on_hardware_event(HardwareEvent::ConnectionChanged(denied), &profile, &macros);
    assert!(!outcome.clear_udev_copied);
    assert_eq!(sync.hardware_error(), None);
}
