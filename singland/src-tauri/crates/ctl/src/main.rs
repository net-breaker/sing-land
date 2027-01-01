use std::process::ExitCode;

fn main() -> ExitCode {
    let code = singland_ctl::cli::run_standalone();
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
