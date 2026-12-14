use serde_json::{Map, Value};

pub const EMAIL_SMTP_PORTS: &[u16] = &[465, 587];

pub fn is_plausible_email_address(address: &str) -> bool {
    let trimmed = address.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = trimmed.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

pub fn is_email_login_input_valid(email: &str, password: &str) -> bool {
    is_plausible_email_address(email) && !password.trim().is_empty()
}

pub fn build_email_login_command(
    email: &str,
    password: &str,
    imap_host: Option<&str>,
    smtp_host: Option<&str>,
    smtp_port: Option<u16>,
) -> String {
    let mut obj = Map::new();
    obj.insert("email".to_string(), Value::String(email.trim().to_string()));
    obj.insert("password".to_string(), Value::String(password.to_string()));
    if let Some(imap) = imap_host.map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("imap_host".to_string(), Value::String(imap.to_string()));
    }
    if let Some(smtp) = smtp_host.map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("smtp_host".to_string(), Value::String(smtp.to_string()));
    }
    if let Some(port) = smtp_port {
        obj.insert("smtp_port".to_string(), Value::Number(port.into()));
    }
    let json = serde_json::to_string(&Value::Object(obj)).unwrap_or_else(|_| "{}".to_string());
    format!("login {json}")
}

/// Returns the bot message only when it is an explicit Email login failure reply.
pub fn email_login_error_message(bot_message: Option<&str>) -> Option<&str> {
    let msg = bot_message?;
    let trimmed = msg.trim_start();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("login email fallito") {
        let rest = &lower["login email fallito".len()..];
        if rest.is_empty() || !rest.chars().next().is_some_and(char::is_alphanumeric) {
            return Some(msg);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_email_and_password() {
        assert!(is_email_login_input_valid("user@example.com", "secret"));
        assert!(!is_email_login_input_valid("not-an-email", "secret"));
        assert!(!is_email_login_input_valid("user@localhost", "secret"));
        assert!(!is_email_login_input_valid("user@example.com", "   "));
    }

    #[test]
    fn builds_valid_json_login_command() {
        let cmd = build_email_login_command(
            " user@example.com ",
            "p@ss\"w\\rd",
            Some("imap.example.com"),
            Some("smtp.example.com"),
            Some(465),
        );
        assert!(cmd.starts_with("login "));
        let parsed: Value = serde_json::from_str(&cmd["login ".len()..]).unwrap();
        assert_eq!(parsed["email"], "user@example.com");
        assert_eq!(parsed["password"], "p@ss\"w\\rd");
        assert_eq!(parsed["imap_host"], "imap.example.com");
        assert_eq!(parsed["smtp_host"], "smtp.example.com");
        assert_eq!(parsed["smtp_port"], 465);
    }

    #[test]
    fn detects_only_explicit_email_login_failure() {
        assert!(email_login_error_message(Some("Login email fallito: credenziali errate")).is_some());
        assert!(email_login_error_message(Some("  LOGIN EMAIL FALLITO")).is_some());
        assert!(email_login_error_message(Some("Connesso a user@example.com")).is_none());
        assert!(email_login_error_message(None).is_none());
    }
}
