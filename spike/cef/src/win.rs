use cef::*;

use crate::run_main;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn RunWinMain(
    instance: sys::HINSTANCE,
    _command_line: *const u8,
    _command_show: i32,
    sandbox_info: *mut u8,
) -> i32 {
    let _library = crate::load_cef();
    let args = args::Args::from(MainArgs { instance });
    let Some(cmd_line) = args.as_cmd_line() else {
        return 1;
    };
    run_main(args.as_main_args(), &cmd_line, sandbox_info);
    0
}
