// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(unix)]
    {
        let mut args = std::env::args_os();
        let _bin = args.next();
        if args.next().is_some_and(|first| first == "ctl") {
            let rest: Vec<std::ffi::OsString> = args.collect();
            let code = singland_ctl::cli::run_subcommand("singland ctl", rest);
            std::process::exit(code);
        }
    }

    singland_lib::run()
}
