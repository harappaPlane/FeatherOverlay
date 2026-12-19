use std::process::ExitCode;

fn main() -> ExitCode {
    // Must execute first before any Win32 monitor/DPI queries (design doc 3.3).
    if let Err(err) = platform_win::enable_per_monitor_dpi_awareness_v2() {
        eprintln!("[dpi] failed to enable Per-Monitor DPI Awareness V2: {err}");
    }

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

    match app::run(opts) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[app] fatal error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let released = platform_win::emergency_release_all_inputs();
        app::request_stop();
        eprintln!(
            "[panic] VR Overlay encountered an unrecoverable error (released {released} stuck inputs): {info}"
        );
        default_hook(info);
    }));
}
