//! What the person and the agent have said, as it is shown.

use crate::text::{append_words, clean};
use crate::wire::{Answer, AnswerKind, Event, Question, StepChange, StepState, TurnEnd};

/// Entries kept; the oldest go first.
const MAX_ENTRIES: usize = 500;

/// A step of the agent, such as a command or a change to a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// Which one, in the words of the agent.
    pub id: String,
    /// What it does, in one line.
    pub title: String,
    /// How it goes.
    pub state: StepState,
    /// The changes to files, and anything else that the agent shows of it.
    pub shown: String,
    /// All that the tool was given, such as a command.
    pub input: String,
}

impl Step {
    /// Whether the agent has not said what the step is.
    pub fn is_blank(&self) -> bool {
        [&self.title, &self.shown, &self.input].iter().all(|text| text.trim().is_empty())
    }
}

/// One thing in the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// What the person asked.
    Person(String),
    /// What the agent said.
    Agent(String),
    /// What the agent did.
    Step(Step),
    /// How a request ended, when it was not well.
    End(TurnEnd),
}

/// A step that waits for the person, as it was when the agent asked: what the agent says of it later
/// does not change what the person is answering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The number of the question.
    pub id: u64,
    /// The step.
    pub step: Step,
    /// What can be answered.
    pub answers: Vec<Answer>,
}

/// What can be done now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// The agent is starting.
    #[default]
    Starting,
    /// It waits for a request.
    Idle,
    /// It works on one.
    Working,
    /// It is gone, for this reason if it failed.
    Closed(Option<String>),
}

/// A conversation with one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conversation {
    /// What was said and done, in order.
    pub entries: Vec<Entry>,
    /// What waits for an answer, in order.
    pub questions: Vec<Pending>,
    /// What can be done now.
    pub state: State,
}

impl Conversation {
    /// Notes a request of the person.
    pub fn ask(&mut self, text: &str) {
        self.push(Entry::Person(clean(text)));
        self.state = State::Working;
    }

    /// Takes what the agent did.
    pub fn receive(&mut self, event: Event) {
        match event {
            Event::Ready => self.state = State::Idle,
            Event::Words(words) => self.say(&words),
            Event::Step(change) => {
                self.change_step(change);
            }
            Event::Question(question) => {
                let Question { id, step, mut answers } = question;
                let step = self.change_step(step);
                if step.is_blank() {
                    // Nobody can say yes to what they do not know.
                    let is_no =
                        |kind| matches!(kind, AnswerKind::Refuse | AnswerKind::RefuseAlways);
                    answers.retain(|answer| is_no(answer.kind));
                }
                self.questions.push(Pending { id, step, answers });
            }
            Event::QuestionGone(id) => self.questions.retain(|question| question.id != id),
            Event::TurnEnded(end) => {
                self.state = State::Idle;
                self.questions.clear();
                match end {
                    TurnEnd::Done => {}
                    TurnEnd::Failed(why) => self.push(Entry::End(TurnEnd::Failed(clean(&why)))),
                    end => self.push(Entry::End(end)),
                }
            }
            Event::Closed(reason) => {
                self.questions.clear();
                self.state = State::Closed(reason.as_deref().map(clean));
            }
        }
    }

    fn say(&mut self, words: &str) {
        if let Some(Entry::Agent(text)) = self.entries.last_mut() {
            append_words(text, words);
        } else if !words.trim().is_empty() {
            let mut text = String::new();
            append_words(&mut text, words);
            self.push(Entry::Agent(text));
        }
    }

    fn change_step(&mut self, change: StepChange) -> Step {
        let known = self.entries.iter_mut().rev().find_map(|entry| match entry {
            Entry::Step(step) if step.id == change.id => Some(step),
            _ => None,
        });
        if let Some(step) = known {
            update(step, change);
            step.clone()
        } else {
            let mut step = Step { id: change.id.clone(), ..Step::default() };
            update(&mut step, change);
            self.push(Entry::Step(step.clone()));
            step
        }
    }

    fn push(&mut self, entry: Entry) {
        if self.entries.len() >= MAX_ENTRIES {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }
}

fn update(step: &mut Step, change: StepChange) {
    if let Some(title) = change.title {
        step.title = title;
    }
    if let Some(state) = change.state {
        step.state = state;
    }
    if let Some(shown) = change.shown {
        step.shown = shown;
    }
    if let Some(input) = change.input {
        step.input = input;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: &str, title: Option<&str>, state: StepState) -> StepChange {
        let title = title.map(str::to_owned);
        StepChange { id: id.into(), title, state: Some(state), ..StepChange::default() }
    }

    #[test]
    fn words_join_until_something_else_happens() {
        let mut talk = Conversation::default();
        talk.receive(Event::Ready);
        talk.ask("hello");
        assert_eq!(talk.state, State::Working);
        talk.receive(Event::Words("I ".into()));
        talk.receive(Event::Words("look".into()));
        talk.receive(Event::Step(step("1", Some("Read"), StepState::Running)));
        talk.receive(Event::Step(step("2", Some("Edit"), StepState::Running)));
        talk.receive(Event::Words("Done".into()));
        talk.receive(Event::Step(step("1", None, StepState::Done)));
        talk.receive(Event::TurnEnded(TurnEnd::Done));
        let read = Step {
            id: "1".into(),
            title: "Read".into(),
            state: StepState::Done,
            ..Step::default()
        };
        let edit = Step {
            id: "2".into(),
            title: "Edit".into(),
            state: StepState::Running,
            ..Step::default()
        };
        assert_eq!(
            talk.entries,
            [
                Entry::Person("hello".into()),
                Entry::Agent("I look".into()),
                Entry::Step(read),
                Entry::Step(edit),
                Entry::Agent("Done".into()),
            ]
        );
        assert_eq!(talk.state, State::Idle);
    }

    #[test]
    fn a_question_goes_when_the_request_ends_or_the_agent_dies() {
        for end in [Event::TurnEnded(TurnEnd::Stopped), Event::Closed(None), Event::QuestionGone(7)]
        {
            let mut talk = Conversation::default();
            let step = step("1", Some("Delete"), StepState::Waiting);
            talk.receive(Event::Question(Question { id: 7, step, answers: vec![] }));
            assert_eq!(talk.questions.len(), 1);
            talk.receive(end);
            assert_eq!(talk.questions, []);
        }
    }

    #[test]
    fn what_a_question_shows_does_not_change_while_it_waits() {
        let mut talk = Conversation::default();
        let mut step = step("1", Some("Read"), StepState::Waiting);
        step.input = Some("path: a".into());
        talk.receive(Event::Step(step.clone()));
        // The question may name only the step, which the person has to see whole.
        let asked = StepChange { id: "1".into(), ..StepChange::default() };
        talk.receive(Event::Question(Question { id: 7, step: asked, answers: vec![] }));
        step.input = Some("path: b".into());
        talk.receive(Event::Step(step));
        assert_eq!(talk.questions[0].step.input, "path: a");
        assert_eq!(talk.questions[0].step.title, "Read");
    }

    #[test]
    fn a_question_that_says_nothing_can_only_be_refused() {
        let answers = [AnswerKind::Allow, AnswerKind::AllowAlways, AnswerKind::Refuse]
            .map(|kind| Answer { id: "x".into(), name: "x".into(), kind })
            .to_vec();
        let mut talk = Conversation::default();
        for title in [None, Some("Delete")] {
            let step = step("1", title, StepState::Waiting);
            talk.receive(Event::Question(Question { id: 7, step, answers: answers.clone() }));
        }
        let kinds = |place: usize| {
            talk.questions[place].answers.iter().map(|answer| answer.kind).collect::<Vec<_>>()
        };
        assert_eq!(kinds(0), [AnswerKind::Refuse]);
        assert_eq!(kinds(1).len(), 3);
    }

    #[test]
    fn the_words_of_a_failure_are_as_safe_as_any() {
        let mut talk = Conversation::default();
        talk.receive(Event::TurnEnded(TurnEnd::Failed("x\u{202e}y".repeat(30_000))));
        let [Entry::End(TurnEnd::Failed(why))] = &talk.entries[..] else { panic!("a failure") };
        assert!(!why.contains('\u{202e}') && why.chars().count() < 21_000);
    }

    #[test]
    fn a_long_conversation_forgets_its_beginning() {
        let mut talk = Conversation::default();
        for number in 0..=MAX_ENTRIES {
            talk.ask(&number.to_string());
        }
        assert_eq!(talk.entries.len(), MAX_ENTRIES);
        assert_eq!(talk.entries.first(), Some(&Entry::Person("1".into())));
    }
}
