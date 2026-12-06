// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if localserver_lib::run_cli_helper_if_requested() {
        return;
    }

    localserver_lib::run()
}
