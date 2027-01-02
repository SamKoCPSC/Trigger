use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use serde_json::json;
use trigger_backend::{BackendApp, BackendConfig, RunningBackend, unix_now};

fn exit_startup_error(msg: &str) -> ! {
    eprintln!(
        "{}",
        json!({
            "event": "startup_error",
            "error": msg,
            "ts": unix_now(),
        })
    );
    std::process::exit(2);
}

fn start_backend(args: &[String]) -> Result<RunningBackend, String> {
    let config = BackendConfig::from_args_and_env(args)?;
    let app = BackendApp::open(config)?;
    RunningBackend::start(app)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let running = match start_backend(&args) {
        Ok(r) => r,
        Err(msg) => exit_startup_error(&msg),
    };

    let shutdown_flag = running.shutdown_flag();
    let server_handle = running.server_handle();
    let ctrlc_flag = shutdown_flag.clone();
    let _ = ctrlc::set_handler(move || {
        ctrlc_flag.store(true, Ordering::Release);
        server_handle.unblock();
    });

    println!(
        "{}",
        json!({
            "event": "backend_started",
            "bind": running.addr().to_string(),
            "db_path": running.app().config.db_path,
            "loopback": running.app().config.is_loopback_bind(),
            "ts": unix_now(),
        })
    );

    // Periodic housekeeping loop until SIGINT / SIGTERM.
    while !shutdown_flag.load(Ordering::Acquire) {
        running.app().matchmaker.tick_housekeeping(unix_now());
        thread::sleep(Duration::from_millis(500));
    }

    println!(
        "{}",
        json!({
            "event": "backend_shutting_down",
            "ts": unix_now(),
        })
    );
    running.shutdown();
}
