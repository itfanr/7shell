use std::sync::OnceLock;

/// The name this machine publishes about itself, used by surfaces that have to
/// tell "this computer" apart from the machines it talks to over SSH.
pub(crate) fn client_hostname() -> String {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        // Windows publishes the name in the environment, so the usual case
        // spawns nothing at all. That matters here: a console program started
        // from a GUI process flashes a console window on screen even when its
        // output is piped, and this can run while the user is looking at a
        // dialog.
        #[cfg(windows)]
        if let Some(name) = std::env::var_os("COMPUTERNAME") {
            let name = name.to_string_lossy().trim().to_string();
            if !name.is_empty() {
                return name;
            }
        }
        let mut cmd = std::process::Command::new("hostname");
        tty7_core::core::proc::hide_console(&mut cmd)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "a 7shell client".to_string())
    })
    .clone()
}
