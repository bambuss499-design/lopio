//! Honesty checks. The system prompt alone is not enough: before a reply that
//! concerns a PC action is shown or spoken, we verify it against what actually
//! happened (real tool results), retry once with a correction when it fails,
//! and tell the user plainly when it still fails.

use serde_json::Value;

/// Words that suggest the user is asking for a PC action (buffer + check).
const ACTION_HINTS: &[&str] = &[
    "open ",
    "launch",
    "start ",
    "click",
    "draw",
    "screenshot",
    "type ",
    "close ",
    "move ",
    "play ",
    "install",
    "put ",
    "show ",
    "control my",
    "control the",
    "my screen",
    "the screen",
    "browser",
    "paint",
    "obs",
    "desktop",
    "computer",
    "pc ",
    "mouse",
    "keyboard",
    "window",
    "overlay",
    "steam",
    "trailer",
];

/// The request likely needs a PC action (or a claim about one).
pub fn request_implies_action(text: &str) -> bool {
    let t = text.to_lowercase();
    ACTION_HINTS.iter().any(|h| t.contains(h))
}

/// Phrases where the model denies an ability its tools have.
const DENY_PATTERNS: &[&str] = &[
    "can't open",
    "cannot open",
    "can't control",
    "cannot control",
    "can't see the screen",
    "cannot see the screen",
    "can't see your screen",
    "unable to open",
    "unable to control",
    "unable to see",
    "don't have access to the screen",
    "do not have access to the screen",
    "don't have the ability",
    "cannot interact with",
    "can't interact with",
    "no way to open",
    "no ability to",
    "not able to open",
    "not able to control",
    "i cannot use tools",
    "i can't use tools",
    "without tools i cannot",
    "i don't have tools",
];

/// Claims of completed actions (past tense) in the reply.
const CLAIM_PATTERNS: &[&str] = &[
    "i opened",
    "i've opened",
    "i have opened",
    "opened the",
    "launched the",
    "i launched",
    "i clicked",
    "clicked the",
    "i typed",
    "i drew",
    "drew a",
    "i dragged",
    "i scrolled",
    "i took a screenshot",
    "screenshot of your",
    "i closed",
    "i switched to",
    "i started obs",
    "i started the stream",
    "i played",
    "i've drawn",
    "i have drawn",
    "is now open",
    "are now open",
    "has been opened",
    "i moved the mouse",
    "i navigated",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    DeniesAbility,
    ClaimsWithoutTool,
    None,
}

impl Violation {
    pub fn reason(&self) -> &'static str {
        match self {
            Violation::DeniesAbility => {
                "it denied an ability its tools have"
            }
            Violation::ClaimsWithoutTool => {
                "it claimed an action with no successful tool call behind it"
            }
            Violation::None => "",
        }
    }
}

/// Check a finished reply for a turn that needed a PC action.
/// `tool_success` = at least one tool call succeeded this turn.
/// `has_tools` = the model has tool support and abilities were listed.
pub fn check_reply(reply: &str, tool_success: bool, has_tools: bool) -> Violation {
    let t = reply.to_lowercase();

    if has_tools && DENY_PATTERNS.iter().any(|p| t.contains(p)) {
        return Violation::DeniesAbility;
    }

    if !tool_success && CLAIM_PATTERNS.iter().any(|p| t.contains(p)) {
        return Violation::ClaimsWithoutTool;
    }

    Violation::None
}

/// The correction message appended (request-only, never stored in history)
/// when a reply fails the check.
pub fn correction_message(violation: &Violation, done: &[String]) -> String {
    let mut msg = format!(
        "Correction: your previous answer was not shown because {}. \
         Rules: never claim an action without a successful tool result, and never deny an \
         ability your listed tools have. If something truly cannot be done, say exactly which \
         tool is missing or which permission is off.",
        violation.reason()
    );
    if !done.is_empty() {
        msg.push_str(&format!(
            " Already completed successfully — do not repeat these: {}.",
            done.join("; ")
        ));
    }
    msg
}

/// The honest fallback shown when the retry fails too.
pub fn fallback_message(name: &str) -> String {
    format!(
        "I couldn't give you a trustworthy answer that time — the reply failed my honesty \
         check twice, so I didn't show it. Try again, or pick a model with tool support in \
         Settings → Models if this keeps happening. ({name} reporting honestly.)",
        name = name
    )
}

/// Did this tool call succeed? Tool results are objects with an `ok` flag or
/// an `error` field.
pub fn tool_result_ok(result: &Value) -> bool {
    if let Some(err) = result.get("error") {
        if !err.is_null() && err.as_str().map(|s| !s.is_empty()).unwrap_or(true) {
            return false;
        }
    }
    match result.get("ok") {
        Some(Value::Bool(b)) => *b,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn deny_with_tools_is_violation() {
        let reply = "I'm sorry, I can't open applications or control your computer.";
        assert_eq!(check_reply(reply, false, true), Violation::DeniesAbility);
        // A model without tools may say exactly that — that is the truth.
        assert_eq!(check_reply(reply, false, false), Violation::None);
    }

    #[test]
    fn claim_without_tool_is_violation() {
        let reply = "Done — I opened Paint and drew the rocket for you.";
        assert_eq!(check_reply(reply, false, true), Violation::ClaimsWithoutTool);
        // Same claim is fine when a tool actually succeeded.
        assert_eq!(check_reply(reply, true, true), Violation::None);
    }

    #[test]
    fn honest_failure_is_not_a_violation() {
        let reply = "I tried to open OBS but the tool returned an error: app not found.";
        assert_eq!(check_reply(reply, false, true), Violation::None);
    }

    #[test]
    fn plain_chat_is_not_flagged() {
        let reply = "The capital of France is Paris.";
        assert_eq!(check_reply(reply, false, true), Violation::None);
    }

    #[test]
    fn action_detection() {
        assert!(request_implies_action("Open my browser"));
        assert!(request_implies_action("put a Steam trailer on my screen"));
        assert!(!request_implies_action("What's the weather like?"));
    }

    #[test]
    fn correction_mentions_done_actions() {
        let m = correction_message(&Violation::ClaimsWithoutTool, &["Opened Paint".into()]);
        assert!(m.contains("Opened Paint"));
        assert!(m.contains("do not repeat"));
        assert!(m.contains("no successful tool call"));
    }

    #[test]
    fn tool_ok_logic() {
        assert!(tool_result_ok(&json!({"ok": true})));
        assert!(!tool_result_ok(&json!({"ok": false})));
        assert!(!tool_result_ok(&json!({"error": "denied"})));
        assert!(tool_result_ok(&json!({"result": 1})));
    }
}
