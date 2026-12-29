use std::process::ExitCode;

use iced::{Size, window};
use openhailstorm::app::App;
use openhailstorm::assets::{APP_ID, FONT_INTER_BYTES, FONT_MONO_BYTES, window_icon};
use openhailstorm::platform::{LockError, SingleInstanceLock};
use openhailstorm::theme::FONT_UI;
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::hidraw::HidrawAdapter;
use openhailstorm_hid::hotplug::LinuxHotplugWatcher;
use openhailstorm_hid::transport::{SystemClock, UDEV_RULE};
use openhailstorm_hid::worker::HardwareWorker;

fn main() -> ExitCode {
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--print-udev-rule")
    {
        println!("{UDEV_RULE}");
        return ExitCode::SUCCESS;
    }
    let _instance_lock = match SingleInstanceLock::acquire_default() {
        Ok(lock) => lock,
        Err(LockError::AlreadyRunning(path)) => {
            eprintln!(
                "openhailstorm is already running (lock held at {}). Exiting.",
                path.display()
            );
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            eprintln!("openhailstorm failed to acquire single-instance lock: {err}");
            return ExitCode::FAILURE;
        }
    };

    let config_dir = ProfileStore::default_config_dir();
    let store = match ProfileStore::open(&config_dir) {
        Ok(store) => store,
        Err(err) => {
            eprintln!(
                "openhailstorm failed to open configuration store at {}: {err}",
                config_dir.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let hardware = HardwareWorker::spawn(
        HidrawAdapter::new(),
        SystemClock,
        LinuxHotplugWatcher::new(),
    );
    let boot_store = std::cell::RefCell::new(Some(store));
    let boot_hw = std::cell::RefCell::new(Some(hardware));

    let window_settings = window::Settings {
        size: Size::new(1360.0, 820.0),
        min_size: Some(Size::new(1120.0, 680.0)),
        icon: window_icon().ok(),
        exit_on_close_request: false,
        platform_specific: window::settings::PlatformSpecific {
            application_id: APP_ID.to_string(),
            ..Default::default()
        },
        ..Default::default()
    };

    let result = iced::application(
        move || {
            let store = boot_store
                .borrow_mut()
                .take()
                .expect("iced boot closure runs once");
            let hardware = boot_hw
                .borrow_mut()
                .take()
                .expect("iced boot closure runs once");
            App::new(store, hardware)
        },
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(App::theme)
    .subscription(App::subscription)
    .window(window_settings)
    .default_font(FONT_UI)
    .font(FONT_INTER_BYTES)
    .font(FONT_MONO_BYTES)
    .run();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("openhailstorm UI error: {err}");
            ExitCode::FAILURE
        }
    }
}
