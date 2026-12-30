use std::process::ExitCode;

fn main() -> ExitCode {
    // Must execute first before any Win32 monitor/DPI queries (design doc 3.3).
    let dpi_err = platform_win::enable_per_monitor_dpi_awareness_v2().err();

    install_panic_hook();

    let opts = match app::parse_cli_args(std::env::args().skip(1)) {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("[cli] {msg}");
            eprintln!("{}", app::cli_usage());
            return ExitCode::FAILURE;
        }
    };

    if opts.show_help {
        println!("{}", app::cli_usage());
        return ExitCode::SUCCESS;
    }
    if opts.show_version {
        println!("{}", app::cli_version());
        return ExitCode::SUCCESS;
    }

    app::logging::init_default_logger();
    if let Some(err) = dpi_err {
        log::warn!("[dpi] failed to enable Per-Monitor DPI Awareness V2: {err}");
    }

    match app::run(opts) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            log::error!("[app] fatal error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        app::request_stop();
        let report = platform_win::emergency_release_all_inputs_checked();
        let mut details = format!("released {}", report.released);
        if report.released < report.total {
            details.push_str(&format!(" (partial {}/{})", report.released, report.total));
        }
        if report.dropped > 0 {
            details.push_str(&format!(", dropped {}", report.dropped));
        }
        if let Some(err) = report.error {
            details.push_str(&format!(", error: {err}"));
        }
        app::logging::write_panic_line(&format!(
            "[panic] VR Overlay encountered an unrecoverable error ({details}): {info}"
        ));
        default_hook(info);
    }));
}
