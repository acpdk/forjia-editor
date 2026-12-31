//! What an agent says, taken out of the messages of the protocol.

use agent_client_protocol::v1::schema::{
    ContentBlock, PermissionOption, PermissionOptionKind, SessionUpdate, StopReason,
    ToolCallContent, ToolCallStatus, ToolCallUpdate,
};
use serde_json::Value;

use crate::text::{append, clean, one_line, short};

/// Letters of the name of an answer, which is a button.
const MAX_NAME: usize = 80;

/// Something that an agent did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// It is ready for a first request.
    Ready,
    /// More words of its answer.
    Words(String),
    /// A step started or changed.
    Step(StepChange),
    /// It waits for the person before it goes on.
    Question(Question),
    /// A question needs no answer any more.
    QuestionGone(u64),
    /// It finished with the last request.
    TurnEnded(TurnEnd),
    /// It cannot be used any more, for this reason if it failed.
    Closed(Option<String>),
}

/// How a request ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnEnd {
    /// The agent finished.
    Done,
    /// The person stopped it.
    Stopped,
    /// It reached a limit of its own.
    Limit,
    /// It did not want to do it.
    Refused,
    /// It failed, in its words.
    Failed(String),
}

/// How a step goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState {
    /// Not started, or waiting for the person.
    #[default]
    Waiting,
    /// Running.
    Running,
    /// Finished.
    Done,
    /// It failed or was refused.
    Failed,
}

/// What is new about a step; `None` is as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepChange {
    /// Which step, in the words of the agent.
    pub id: String,
    /// What it does, in one line.
    pub title: Option<String>,
    /// How it goes.
    pub state: Option<StepState>,
    /// The changes to files, and anything else that the agent shows of it.
    pub shown: Option<String>,
    /// All that the tool was given, such as a command.
    pub input: Option<String>,
}

/// What an answer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerKind {
    /// Yes, this time.
    Allow,
    /// Yes, and do not ask again.
    AllowAlways,
    /// No, this time.
    Refuse,
    /// No, and do not ask again.
    RefuseAlways,
}

/// One of the answers that an agent accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// How the agent calls it.
    pub id: String,
    /// Its name, in the words of the agent.
    pub name: String,
    /// What it does.
    pub kind: AnswerKind,
}

/// A step that waits for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Its number in this session.
    pub id: u64,
    /// The step, with what the agent said of it in the question.
    pub step: StepChange,
    /// What can be answered.
    pub answers: Vec<Answer>,
}

/// What a person wants to know of an update, if anything.
pub fn event_of(update: SessionUpdate) -> Option<Event> {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => match chunk.content {
            ContentBlock::Text(text) => Some(Event::Words(text.text)),
            _ => None,
        },
        SessionUpdate::ToolCall(call) => Some(Event::Step(StepChange {
            id: call.tool_call_id.to_string(),
            title: Some(one_line(&call.title)),
            state: Some(state_of(call.status)),
            shown: shown_of(&call.content),
            input: call.raw_input.as_ref().and_then(input_of),
        })),
        SessionUpdate::ToolCallUpdate(change) => Some(Event::Step(step_of(change))),
        _ => None,
    }
}

/// The step of an update.
pub fn step_of(change: ToolCallUpdate) -> StepChange {
    let fields = change.fields;
    StepChange {
        id: change.tool_call_id.to_string(),
        title: fields.title.map(|title| one_line(&title)),
        state: fields.status.map(state_of),
        shown: shown_of(&fields.content.unwrap_or_default()),
        input: fields.raw_input.as_ref().and_then(input_of),
    }
}

/// The answer that an option of the protocol is, if this editor can explain it.
pub fn answer_of(option: PermissionOption) -> Option<Answer> {
    let kind = match option.kind {
        PermissionOptionKind::AllowOnce => AnswerKind::Allow,
        PermissionOptionKind::AllowAlways => AnswerKind::AllowAlways,
        PermissionOptionKind::RejectOnce => AnswerKind::Refuse,
        PermissionOptionKind::RejectAlways => AnswerKind::RefuseAlways,
        _ => return None,
    };
    Some(Answer {
        id: option.option_id.to_string(),
        name: short(&one_line(&option.name), MAX_NAME),
        kind,
    })
}

/// How a request ended.
pub fn turn_end_of(reason: StopReason) -> TurnEnd {
    match reason {
        StopReason::Cancelled => TurnEnd::Stopped,
        StopReason::Refusal => TurnEnd::Refused,
        StopReason::MaxTokens | StopReason::MaxTurnRequests => TurnEnd::Limit,
        _ => TurnEnd::Done,
    }
}

fn state_of(status: ToolCallStatus) -> StepState {
    match status {
        ToolCallStatus::InProgress => StepState::Running,
        ToolCallStatus::Completed => StepState::Done,
        ToolCallStatus::Failed => StepState::Failed,
        _ => StepState::Waiting,
    }
}

/// What the agent shows of a step. Nothing is left out without a mark.
fn shown_of(content: &[ToolCallContent]) -> Option<String> {
    let mut shown = String::new();
    for part in content {
        match part {
            ToolCallContent::Diff(diff) => {
                append(&mut shown, &format!("{}\n", diff.path.display()));
                append(&mut shown, &marked('-', diff.old_text.as_deref().unwrap_or_default()));
                append(&mut shown, &marked('+', &diff.new_text));
            }
            ToolCallContent::Content(content) => match &content.content {
                ContentBlock::Text(text) => append(&mut shown, &format!("{}\n", text.text)),
                _ => append(&mut shown, NOT_TEXT),
            },
            _ => append(&mut shown, NOT_TEXT),
        }
    }
    (!shown.is_empty()).then_some(shown)
}

/// In the place of a picture, a terminal or anything else that is no text.
const NOT_TEXT: &str = "[?]\n";

fn marked(mark: char, text: &str) -> String {
    text.lines().map(|line| format!("{mark} {line}\n")).collect()
}

/// `command: ls` for each field, which reads better than JSON and leaves nothing out.
fn input_of(input: &Value) -> Option<String> {
    let text = |value: &Value| value.as_str().map_or_else(|| value.to_string(), str::to_owned);
    let whole = match input {
        Value::Null => String::new(),
        Value::Object(fields) => {
            fields.iter().map(|(name, value)| format!("{name}: {}\n", text(value))).collect()
        }
        other => text(other),
    };
    (!whole.is_empty()).then(|| clean(&whole))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(update: Value) -> Option<Event> {
        event_of(serde_json::from_value(update).unwrap())
    }

    #[test]
    fn every_word_of_the_protocol_has_its_meaning() {
        let answer = |kind: &str| {
            let option = json!({"optionId": "1", "name": "Yes", "kind": kind});
            answer_of(serde_json::from_value(option).unwrap()).map(|answer| answer.kind)
        };
        assert_eq!(answer("allow_once"), Some(AnswerKind::Allow));
        assert_eq!(answer("allow_always"), Some(AnswerKind::AllowAlways));
        assert_eq!(answer("reject_once"), Some(AnswerKind::Refuse));
        assert_eq!(answer("reject_always"), Some(AnswerKind::RefuseAlways));

        assert_eq!(turn_end_of(StopReason::EndTurn), TurnEnd::Done);
        assert_eq!(turn_end_of(StopReason::Cancelled), TurnEnd::Stopped);
        assert_eq!(turn_end_of(StopReason::Refusal), TurnEnd::Refused);
        assert_eq!(turn_end_of(StopReason::MaxTokens), TurnEnd::Limit);
        assert_eq!(turn_end_of(StopReason::MaxTurnRequests), TurnEnd::Limit);

        assert_eq!(state_of(ToolCallStatus::Pending), StepState::Waiting);
        assert_eq!(state_of(ToolCallStatus::InProgress), StepState::Running);
        assert_eq!(state_of(ToolCallStatus::Completed), StepState::Done);
        assert_eq!(state_of(ToolCallStatus::Failed), StepState::Failed);
    }

    #[test]
    fn a_command_is_shown_whole() {
        let step =
            event(json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "Run\nit",
            "kind": "execute", "status": "pending",
            "rawInput": {"command": "cargo test", "cwd": "/tmp", "limit": 3}}));
        let Some(Event::Step(step)) = step else { panic!("a step") };
        assert_eq!(step.title.as_deref(), Some("Run \u{21b5} it"));
        assert_eq!(step.input.as_deref(), Some("command: cargo test\ncwd: /tmp\nlimit: 3\n"));
        assert_eq!(step.state, Some(StepState::Waiting));
    }

    #[test]
    fn a_change_to_a_file_shows_what_goes_and_what_comes() {
        let step = event(json!({"sessionUpdate": "tool_call_update", "toolCallId": "1",
            "status": "completed", "rawInput": {"then": "ls"}, "content": [
                {"type": "content", "content": {"type": "text", "text": "and rm b"}},
                {"type": "terminal", "terminalId": "t"},
                {"type": "diff", "path": "/g/game.yaml", "oldText": "a: 1", "newText": "a: 2\nb: 3"}]}));
        let Some(Event::Step(step)) = step else { panic!("a step") };
        assert_eq!(
            step.shown.as_deref(),
            Some("and rm b\n[?]\n/g/game.yaml\n- a: 1\n+ a: 2\n+ b: 3\n")
        );
        assert_eq!(step.input.as_deref(), Some("then: ls\n"), "the change does not hide it");
        assert_eq!((step.title, step.state), (None, Some(StepState::Done)));
    }

    #[test]
    fn what_the_window_does_not_show_is_left_out() {
        let thought = json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "x"}});
        assert_eq!(event(thought), None);
        let picture = json!({"sessionUpdate": "agent_message_chunk",
            "content": {"type": "image", "data": "", "mimeType": "image/png"}});
        assert_eq!(event(picture), None);
    }
}
