#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brand;
mod identity;
mod install;
mod paths;
mod process;
mod registry;
mod shortcuts;
mod theme;
mod ui;
mod ui_install;
mod ui_uninstall;
mod uninstall;

struct Arguments {
    uninstall: bool,
    silent: bool,
    detached: bool,
}

impl Arguments {
    fn from_environment() -> Self {
        let values: Vec<String> = std::env::args().skip(1).collect();

        Self {
            uninstall: values.iter().any(|value| value == "--uninstall"),
            silent: values.iter().any(|value| value == "--silent"),
            detached: values.iter().any(|value| value == "--detached"),
        }
    }

    fn is_unattended(&self) -> bool {
        self.silent || self.detached
    }
}

fn main() {
    std::process::exit(run(Arguments::from_environment()));
}

fn run(arguments: Arguments) -> i32 {
    if !arguments.uninstall {
        return match arguments.silent {
            true => install::run_silent(),
            false => ui_install::run(),
        };
    }

    match arguments.is_unattended() {
        true => uninstall::run_silent(),
        false => ui_uninstall::run(),
    }
}
