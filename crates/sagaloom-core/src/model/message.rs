//! A turn of a chat with a model: who says it and what.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "system" => Some(Role::System),
            "user" => Some(Role::User),
            "assistant" => Some(Role::Assistant),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

pub type Messages = Vec<Message>;

impl Message {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Message { role, content: content.into() }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(Role::Assistant, content)
    }

    /// A conversation as the UI or plan.json keeps it: turns with a role it
    /// doesn't know, or no text, are left out.
    pub fn list(turns: &[Value]) -> Messages {
        turns
            .iter()
            .filter_map(|t| {
                let role = Role::parse(t.get("role")?.as_str()?)?;
                Some(Message::new(role, t.get("content").and_then(Value::as_str).unwrap_or("")))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn messages_go_out_as_providers_take_them() {
        assert_eq!(serde_json::to_value(Message::user("Hi")).unwrap(), json!({ "role": "user", "content": "Hi" }));
    }

    #[test]
    fn a_conversation_from_the_ui_keeps_only_real_turns() {
        let turns = [
            json!({ "role": "user", "content": "Jo" }),
            json!({ "role": "tool", "content": "x" }),
            json!("hi"),
            json!({ "role": "assistant" }),
        ];
        assert_eq!(Message::list(&turns), vec![Message::user("Jo"), Message::assistant("")]);
    }
}
