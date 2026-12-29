//! How the client is started: the one-time login a launcher hands over on the command line, and the game's folder.

use std::fmt;
use std::path::Path;

/// A login from the launcher, good for one try: the server takes its token once, within two minutes.
pub struct Ticket {
    pub token: String,
    /// The account the token is for; empty when the launcher didn't say (the server then goes by the token).
    pub username: String,
}

/// Never the token itself, so no log or panic message can hold it.
impl fmt::Debug for Ticket {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Ticket").field("username", &self.username).finish_non_exhaustive()
    }
}

/// The longest token taken from the command line (Vigrid's have 32 characters).
const TOKEN_MAX: usize = 256;

/// The login in the client's arguments, as the official client takes it: `1sak1 -t:<token> <username> 0 vigrid`. The
/// rest of the arguments mean nothing here.
pub fn ticket(arguments: impl IntoIterator<Item = String>) -> Option<Ticket> {
    let mut arguments = arguments.into_iter();
    let token = arguments.find_map(|argument| argument.strip_prefix("-t:").map(str::to_owned))?;
    if token.is_empty() || token.len() > TOKEN_MAX {
        return None;
    }
    Some(Ticket { token, username: arguments.next().unwrap_or_default() })
}

/// The game data in `folder` when no switch names it: its DATA.INI, as the official client reads, else data.grf. None
/// when it has neither.
pub fn game_data(folder: &Path) -> Option<&'static str> {
    ["DATA.INI", "data.grf"].into_iter().find(|name| folder.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<(String, String)> {
        ticket(line.split(' ').map(str::to_owned)).map(|ticket| (ticket.token, ticket.username))
    }

    #[test]
    fn reads_the_launchers_arguments() {
        let token = "AbCdEfGhIjKlMnOpQrStUvWxYz012-_9";
        assert_eq!(read(&format!("1sak1 -t:{token} razi 0 vigrid")), Some((token.into(), "razi".into())));
        assert_eq!(read(&format!("-t:{token}")), Some((token.into(), String::new())));
        assert_eq!(read("1sak1"), None);
        assert_eq!(read("1sak1 -t: razi"), None);
        assert_eq!(read(&format!("-t:{}", "a".repeat(TOKEN_MAX + 1))), None);
    }

    #[test]
    fn a_ticket_prints_without_its_token() {
        let printed = format!("{:?}", Ticket { token: "secret-token".into(), username: "razi".into() });
        assert!(printed.contains("razi") && !printed.contains("secret"), "{printed}");
    }

    #[test]
    fn data_ini_goes_before_data_grf() {
        let folder = std::env::temp_dir().join(format!("rustnarok-launch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let empty = game_data(&folder);
        std::fs::write(folder.join("data.grf"), b"").unwrap();
        let archive = game_data(&folder);
        std::fs::write(folder.join("DATA.INI"), b"").unwrap();
        let listed = game_data(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!((empty, archive, listed), (None, Some("data.grf"), Some("DATA.INI")));
    }
}
