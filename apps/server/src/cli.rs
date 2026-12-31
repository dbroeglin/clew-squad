//! Command-line options. There is no option for the listen address.

use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: clew-server [--port <PORT>] [--ui-dir <DIR>] [--packs-dir <DIR>] [--data-dir <DIR>]

Serves Clew to one learner on http://127.0.0.1 only and prints the URL to open.

  --port <PORT>       Port on 127.0.0.1 (default: a free port)
  --ui-dir <DIR>      Built UI directory (default: ui/dist in this checkout)
  --packs-dir <DIR>   Folder of course packs (default: packs in this checkout);
                      packs in <data dir>/packs are loaded too
  --data-dir <DIR>    Learner data and installed packs (default: the OS
                      per-user data folder, io.github.dbroeglin.clew/server)
  -h, --help          Show this help

Set CLEW_FAKE_AI to complete, network-loss, partial, quota or slow to choose
the simulated AI scenario (default: complete).";

/// The desktop app's identifier; the server keeps its data in a `server`
/// folder beside the desktop data so the two never share a device log.
const APP_ID: &str = "io.github.dbroeglin.clew";

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub port: u16,
    pub ui_dir: PathBuf,
    pub packs_dir: PathBuf,
    /// `None` means [`default_data_dir`].
    pub data_dir: Option<PathBuf>,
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
        packs_dir: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs")),
        data_dir: None,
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
            "--packs-dir" => options.packs_dir = value("--packs-dir")?.into(),
            "--data-dir" => options.data_dir = Some(value("--data-dir")?.into()),
            other => return Err(format!("unknown option: {other}")),
        }
    }
    Ok(Command::Run(options))
}

pub fn default_data_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|dir| dir.join(APP_ID).join("server"))
        .ok_or_else(|| "no per-user data folder on this system; pass --data-dir".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn parses_port_and_dirs() {
        let Ok(Command::Run(options)) = parse(args(&[
            "--port",
            "8080",
            "--ui-dir",
            "dist",
            "--packs-dir",
            "packs",
            "--data-dir",
            "data",
        ])) else {
            panic!("expected options");
        };
        assert_eq!(options.port, 8080);
        assert_eq!(options.ui_dir, PathBuf::from("dist"));
        assert_eq!(options.packs_dir, PathBuf::from("packs"));
        assert_eq!(options.data_dir, Some(PathBuf::from("data")));

        let Ok(Command::Run(defaults)) = parse(args(&[])) else {
            panic!("expected options");
        };
        assert!(defaults.packs_dir.join("sample-pt/pack.yaml").is_file());
        assert_eq!(defaults.data_dir, None);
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
