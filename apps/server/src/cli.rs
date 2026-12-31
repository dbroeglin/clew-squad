//! Command-line options. There is no option for the listen address.

use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: clew-server [--port <PORT>] [--ui-dir <DIR>]

Serves Clew to one learner on http://127.0.0.1 only and prints the URL to open.

  --port <PORT>    Port on 127.0.0.1 (default: a free port)
  --ui-dir <DIR>   Built UI directory (default: ui/dist in this checkout)
  -h, --help       Show this help";

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub port: u16,
    pub ui_dir: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Options),
    Help,
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut options = Options {
        port: 0,
        ui_dir: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/dist")),
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--port" => {
                let port = value("--port")?;
                options.port = port.parse().map_err(|_| format!("invalid port: {port}"))?;
            }
            "--ui-dir" => options.ui_dir = value("--ui-dir")?.into(),
            other => return Err(format!("unknown option: {other}")),
        }
    }
    Ok(Command::Run(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn parses_port_and_ui_dir() {
        let Ok(Command::Run(options)) = parse(args(&["--port", "8080", "--ui-dir", "dist"])) else {
            panic!("expected options");
        };
        assert_eq!(options.port, 8080);
        assert_eq!(options.ui_dir, PathBuf::from("dist"));
    }

    #[test]
    fn offers_no_way_to_listen_on_another_address() {
        for list in [
            &["--host", "0.0.0.0"][..],
            &["--bind", "0.0.0.0:80"],
            &["--address", "::"],
            &["--listen", "0.0.0.0"],
            &["0.0.0.0"],
        ] {
            assert!(parse(args(list)).is_err(), "{list:?}");
        }
        assert!(!USAGE.contains("--host"));
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse(args(&["--port", "70000"])).is_err());
        assert!(parse(args(&["--port"])).is_err());
    }
}
