//! One agent at work, in a thread of its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, Implementation, InitializeRequest, InitializeResponse,
    NewSessionRequest, PromptRequest, PromptResponse, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome, SessionId,
    SessionNotification, TextContent,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client, ConnectTo, Error};
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::{Either, select};

use crate::installed::Installed;
use crate::wire::{Event, Question, TurnEnd, answer_of, event_of, step_of, turn_end_of};

/// What the window asks of the thread of an agent.
#[derive(Debug, PartialEq, Eq)]
pub enum Order {
    /// A request, in the words of the person.
    Ask(String),
    /// The answer to a question.
    Answer(u64, String),
    /// Leave the request.
    Stop,
}

/// An agent that is running. Dropping it ends the agent.
pub struct Session {
    /// What the agent does, in order.
    pub events: Receiver<Event>,
    orders: UnboundedSender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl Session {
    /// Starts an agent in the folder of a game. `wake` is called after each event.
    pub fn start(agent: Installed, root: &Path, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let config =
            AcpAgentConfig::new(agent.program).args(agent.arguments).envs(agent.environment);
        Self::start_with(AcpAgent::new(config), root, wake)
    }

    fn start_with(
        agent: impl ConnectTo<Client> + 'static,
        root: &Path,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let (send, events) = mpsc::channel();
        let (orders, on_order) = unbounded();
        let root = root.to_owned();
        let outbox = Outbox(Arc::new(move |event| {
            // It fails only when the window has closed the conversation.
            drop(send.send(event));
            wake();
        }));
        let thread = thread::spawn(move || {
            let result = futures::executor::block_on(talk(agent, root, on_order, &outbox));
            outbox.send(Event::Closed(result.err().map(|error| words_of(&error))));
        });
        Self { events, orders, thread: Some(thread) }
    }

    /// A session without an agent, for tests: what it says and what it is asked.
    #[cfg(feature = "pretend")]
    pub fn pretend() -> (Self, mpsc::Sender<Event>, UnboundedReceiver<Order>) {
        let (send, events) = mpsc::channel();
        let (orders, on_order) = unbounded();
        (Self { events, orders, thread: None }, send, on_order)
    }

    /// Asks the agent for something. It has to be idle.
    pub fn ask(&self, text: &str) {
        self.order(Order::Ask(text.to_owned()));
    }

    /// Answers a question with one of its answers.
    pub fn answer(&self, question: u64, answer: &str) {
        self.order(Order::Answer(question, answer.to_owned()));
    }

    /// Asks the agent to leave what it is doing. What waits for an answer is refused.
    pub fn stop(&self) {
        self.order(Order::Stop);
    }

    /// Ends the agent and waits until it is gone, which takes at most a few seconds.
    pub fn finish(mut self) {
        self.orders.close_channel();
        if let Some(thread) = self.thread.take() {
            // The thread fails only by a mistake in it, and nothing is left to do about it here.
            drop(thread.join());
        }
    }

    fn order(&self, order: Order) {
        // It fails only when the agent is gone, which `Event::Closed` tells.
        drop(self.orders.unbounded_send(order));
    }
}

#[derive(Clone)]
struct Outbox(Arc<dyn Fn(Event) + Send + Sync>);

impl Outbox {
    fn send(&self, event: Event) {
        (self.0)(event);
    }
}

/// Questions that the person has not answered, by number.
#[derive(Clone, Default)]
struct Waiting(Arc<Mutex<Numbered>>);

/// The last number given, and what waits by its number.
type Numbered = (u64, BTreeMap<u64, Responder<RequestPermissionResponse>>);

impl Waiting {
    fn add(&self, responder: Responder<RequestPermissionResponse>) -> u64 {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.0 = waiting.0.saturating_add(1);
        let id = waiting.0;
        waiting.1.insert(id, responder);
        id
    }

    fn take(&self, id: u64) -> Option<Responder<RequestPermissionResponse>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1.remove(&id)
    }

    fn cancel_all(&self) -> Result<(), Error> {
        let waiting = std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner).1);
        for responder in waiting.into_values() {
            responder
                .respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled))?;
        }
        Ok(())
    }
}

async fn talk(
    agent: impl ConnectTo<Client> + 'static,
    root: PathBuf,
    orders: UnboundedReceiver<Order>,
    outbox: &Outbox,
) -> Result<(), Error> {
    let waiting = Waiting::default();
    let (on_update, on_question, asked) = (outbox.clone(), outbox.clone(), waiting.clone());
    Client
        .v1()
        .on_receive_notification(
            async move |update: SessionNotification, _connection| {
                if let Some(event) = event_of(update.update) {
                    on_update.send(event);
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, connection| {
                let answers = request.options.into_iter().filter_map(answer_of).collect();
                let step = step_of(request.tool_call);
                let withdrawn = responder.cancellation();
                let id = asked.add(responder);
                on_question.send(Event::Question(Question { id, step, answers }));
                let (asked, on_question) = (asked.clone(), on_question.clone());
                connection.spawn(async move {
                    withdrawn.cancelled().await;
                    if let Some(responder) = asked.take(id) {
                        on_question.send(Event::QuestionGone(id));
                        responder.respond(RequestPermissionResponse::new(
                            RequestPermissionOutcome::Cancelled,
                        ))?;
                    }
                    Ok(())
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(agent, async move |connection: ConnectionTo<Agent>| {
            let driver = Driver { connection, waiting, outbox: outbox.clone() };
            driver.run(root, orders).await
        })
        .await
}

struct Driver {
    connection: ConnectionTo<Agent>,
    waiting: Waiting,
    outbox: Outbox,
}

impl Driver {
    async fn run(self, root: PathBuf, mut orders: UnboundedReceiver<Order>) -> Result<(), Error> {
        let opening = Box::pin(self.open(root));
        // No order is given before `Ready`, so what comes first is the end of the window.
        let session = match select(opening, orders.next()).await {
            Either::Left((session, _)) => session?,
            Either::Right(_) => return Ok(()),
        };
        self.outbox.send(Event::Ready);
        loop {
            let closed = Box::pin(self.connection.incoming_closed());
            let order = match select(orders.next(), closed).await {
                Either::Left((Some(order), _)) => order,
                Either::Left((None, _)) => return Ok(()),
                Either::Right(_) => return Err(failure("the agent closed")),
            };
            self.obey(order, &session)?;
        }
    }

    async fn open(&self, root: PathBuf) -> Result<SessionId, Error> {
        let editor = Implementation::new("forjia-editor", env!("CARGO_PKG_VERSION"));
        let hello = InitializeRequest::new(ProtocolVersion::V1).client_info(editor);
        let agent: InitializeResponse = self.connection.send_request(hello).block_task().await?;
        if agent.protocol_version != ProtocolVersion::V1 {
            return Err(failure("it speaks another version of the Agent Client Protocol"));
        }
        let session =
            self.connection.send_request(NewSessionRequest::new(root)).block_task().await?;
        Ok(session.session_id)
    }

    fn obey(&self, order: Order, session: &SessionId) -> Result<(), Error> {
        match order {
            Order::Ask(text) => {
                let words = vec![ContentBlock::Text(TextContent::new(text))];
                let (outbox, waiting) = (self.outbox.clone(), self.waiting.clone());
                self.connection
                    .send_request(PromptRequest::new(session.clone(), words))
                    .on_receiving_result(async move |result: Result<PromptResponse, Error>| {
                        waiting.cancel_all()?;
                        let end = match result {
                            Ok(response) => turn_end_of(response.stop_reason),
                            Err(error) => TurnEnd::Failed(words_of(&error)),
                        };
                        outbox.send(Event::TurnEnded(end));
                        Ok(())
                    })
            }
            Order::Answer(question, answer) => {
                let Some(responder) = self.waiting.take(question) else { return Ok(()) };
                self.outbox.send(Event::QuestionGone(question));
                let chosen = SelectedPermissionOutcome::new(answer);
                responder.respond(RequestPermissionResponse::new(
                    RequestPermissionOutcome::Selected(chosen),
                ))
            }
            Order::Stop => {
                self.connection.send_notification(CancelNotification::new(session.clone()))?;
                self.waiting.cancel_all()
            }
        }
    }
}

fn failure(why: &str) -> Error {
    Error::internal_error().data(why)
}

/// What an error says to a person: its details, when it has them.
fn words_of(error: &Error) -> String {
    match &error.data {
        Some(serde_json::Value::String(why)) => why.clone(),
        Some(data) => format!("{}: {data}", error.message),
        None => error.message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use agent_client_protocol::v1::schema::{
        ContentChunk, NewSessionResponse, PermissionOption, PermissionOptionKind, SessionUpdate,
        StopReason, ToolCallUpdate, ToolCallUpdateFields,
    };

    use super::*;
    use crate::wire::AnswerKind;

    const LONG: Duration = Duration::from_secs(20);

    /// An agent that asks before it does anything, says what it was answered and ends.
    fn careful_agent() -> impl ConnectTo<Client> + 'static {
        Agent
            .v1()
            .on_receive_request(
                async |hello: InitializeRequest, responder, _| {
                    responder.respond(InitializeResponse::new(hello.protocol_version))
                },
                agent_client_protocol::on_receive_request!(),
            )
            .on_receive_request(
                async |_: NewSessionRequest, responder, _| {
                    responder.respond(NewSessionResponse::new("one"))
                },
                agent_client_protocol::on_receive_request!(),
            )
            .on_receive_request(
                async |request: PromptRequest, responder, connection: ConnectionTo<Client>| {
                    let client = connection.clone();
                    connection.spawn(async move {
                        let session = request.session_id;
                        let fields = ToolCallUpdateFields::new().title("Delete the level");
                        let options = [
                            ("yes", PermissionOptionKind::AllowOnce),
                            ("no", PermissionOptionKind::RejectOnce),
                        ]
                        .map(|(id, kind)| PermissionOption::new(id, id, kind));
                        let question = RequestPermissionRequest::new(
                            session.clone(),
                            ToolCallUpdate::new("step", fields),
                            options.to_vec(),
                        );
                        let answer = client.send_request(question).block_task().await?;
                        let RequestPermissionOutcome::Selected(chosen) = answer.outcome else {
                            return responder.respond(PromptResponse::new(StopReason::Cancelled));
                        };
                        let words = TextContent::new(chosen.option_id.to_string());
                        let chunk = ContentChunk::new(ContentBlock::Text(words));
                        client.send_notification(SessionNotification::new(
                            session,
                            SessionUpdate::AgentMessageChunk(chunk),
                        ))?;
                        responder.respond(PromptResponse::new(StopReason::EndTurn))
                    })
                },
                agent_client_protocol::on_receive_request!(),
            )
    }

    fn next(session: &Session) -> Event {
        session.events.recv_timeout(LONG).unwrap()
    }

    fn asked() -> (Session, Question) {
        let session = Session::start_with(careful_agent(), &std::env::temp_dir(), || {});
        assert_eq!(next(&session), Event::Ready);
        session.ask("make it shorter");
        let Event::Question(question) = next(&session) else { panic!("a question") };
        (session, question)
    }

    #[test]
    fn nothing_is_answered_until_the_person_does() {
        let (session, question) = asked();
        assert_eq!(question.step.title.as_deref(), Some("Delete the level"));
        let kinds: Vec<AnswerKind> = question.answers.iter().map(|answer| answer.kind).collect();
        assert_eq!(kinds, [AnswerKind::Allow, AnswerKind::Refuse]);
        assert!(session.events.recv_timeout(Duration::from_millis(300)).is_err());

        session.answer(question.id, "no");
        assert_eq!(next(&session), Event::QuestionGone(question.id));
        assert_eq!(next(&session), Event::Words("no".into()));
        assert_eq!(next(&session), Event::TurnEnded(TurnEnd::Done));
        // It is too late for another answer, and the next request is still served.
        session.answer(question.id, "yes");
        session.ask("again");
        assert!(matches!(next(&session), Event::Question(_)));
    }

    #[test]
    fn stopping_refuses_what_was_waiting() {
        let (session, _) = asked();
        session.stop();
        assert_eq!(next(&session), Event::TurnEnded(TurnEnd::Stopped));
    }

    fn program(name: &str, arguments: &[&str]) -> Installed {
        Installed {
            name: name.into(),
            program: name.into(),
            arguments: arguments.iter().map(|text| (*text).to_owned()).collect(),
            environment: Vec::new(),
        }
    }

    #[test]
    fn an_agent_that_cannot_start_says_why() {
        let agent = program("no-such-program-as-this", &[]);
        let session = Session::start(agent, &std::env::temp_dir(), || {});
        let Event::Closed(Some(why)) = next(&session) else { panic!("a reason") };
        assert!(!why.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_dies_tells_its_last_words() {
        let agent = program("/bin/sh", &["-c", "echo you have to sign in >&2; exit 3"]);
        let session = Session::start(agent, &std::env::temp_dir(), || {});
        let Event::Closed(Some(why)) = next(&session) else { panic!("a reason") };
        assert!(why.contains("you have to sign in"), "{why}");
    }

    #[cfg(unix)]
    #[test]
    fn closing_ends_an_agent_that_never_answers_and_what_it_started() {
        let folder = tempfile::tempdir().unwrap();
        let note = folder.path().join("pid");
        let script = format!("sleep 60 & echo $! > {}; wait", note.display());
        let session = Session::start(program("/bin/sh", &["-c", &script]), folder.path(), || {});
        let start = std::time::Instant::now();
        let child = loop {
            match std::fs::read_to_string(&note) {
                Ok(text) if text.ends_with('\n') => break text.trim().to_owned(),
                _ => assert!(start.elapsed() < LONG),
            }
            thread::sleep(Duration::from_millis(10));
        };
        session.finish();
        let is_running = || {
            std::process::Command::new("kill")
                .args(["-0", &child])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success()
        };
        while is_running() {
            assert!(start.elapsed() < LONG, "what the agent started is still running");
            thread::sleep(Duration::from_millis(10));
        }
    }
}
