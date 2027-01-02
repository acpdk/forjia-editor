//! One agent at work, in a thread of its own.

use std::collections::BTreeMap;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, Implementation, InitializeRequest, InitializeResponse,
    NewSessionRequest, PromptRequest, PromptResponse, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome, SessionId,
    SessionNotification, TextContent,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client, ConnectTo, Error};
use async_io::Timer;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::channel::oneshot;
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

/// Tells ForjIA, which the agent runs, that each message is a request of its own: a small change ends
/// when it is done, without going on with the whole game.
const ONE_REQUEST: (&str, &str) = ("FORJIA_ONE_REQUEST", "1");
/// Time that an agent has to leave by itself once it is closed. After it, it is killed.
const TIME_TO_LEAVE: Duration = Duration::from_secs(3);
/// Events that wait for the window. An agent that says more in the meantime has to wait too.
const MAX_EVENTS: usize = 1_000;

/// An agent that is running. Dropping it ends the agent.
pub struct Session {
    /// What the agent does, in order.
    pub events: Receiver<Event>,
    orders: UnboundedSender<Order>,
    thread: Option<JoinHandle<()>>,
    closed: Closed,
}

/// When the person closed the agent, once they have.
#[derive(Clone, Default)]
struct Closed(Arc<OnceLock<Instant>>);

impl Closed {
    fn set(&self) {
        self.0.get_or_init(Instant::now);
    }

    /// Leaves the thread of the conversation when the time of the agent is over, which drops the
    /// agent and so kills it.
    ///
    /// While an agent writes faster than it is read, the library goes from line to line and lets
    /// nothing else run, not even a timer. From what it calls for each line this is the only way
    /// out.
    fn leave_if_late(&self) {
        if self.0.get().is_some_and(|closed| closed.elapsed() >= TIME_TO_LEAVE) {
            resume_unwind(Box::new("the agent did not leave in time"));
        }
    }
}

impl Session {
    /// Starts an agent in the folder of a game. `wake` is called after each event.
    pub fn start(agent: Installed, root: &Path, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let config = AcpAgentConfig::new(agent.program)
            .args(agent.arguments)
            .envs(agent.environment)
            .envs([ONE_REQUEST]);
        let closed = Closed::default();
        let on_line = closed.clone();
        let agent = AcpAgent::new(config).with_debug(move |_, _| on_line.leave_if_late());
        Self::start_with(agent, root, wake, closed)
    }

    fn start_with(
        agent: impl ConnectTo<Client> + 'static,
        root: &Path,
        wake: impl Fn() + Send + Sync + 'static,
        closed: Closed,
    ) -> Self {
        let (send, events) = mpsc::sync_channel(MAX_EVENTS);
        let (orders, on_order) = unbounded();
        let root = root.to_owned();
        let on_event = closed.clone();
        let outbox = Outbox(Arc::new(move |event| {
            on_event.leave_if_late();
            // It fails only when the window has closed the conversation.
            drop(send.send(event));
            wake();
        }));
        let thread = thread::spawn(move || {
            let (leaving, on_leaving) = oneshot::channel();
            let talk = Box::pin(talk(agent, root, on_order, &outbox, leaving));
            let late = Box::pin(async {
                // It never says anything: it is dropped when the conversation ends.
                on_leaving.await.ok();
                Timer::after(TIME_TO_LEAVE).await;
            });
            let result = match futures::executor::block_on(select(late, talk)) {
                // Dropping the conversation kills the agent and what it started.
                Either::Left(_) => Ok(()),
                Either::Right((result, _)) => result,
            };
            outbox.send(Event::Closed(result.err().map(|error| words_of(&error))));
        });
        Self { events, orders, thread: Some(thread), closed }
    }

    /// A session without an agent, for tests: what it says and what it is asked.
    #[cfg(any(test, feature = "pretend"))]
    pub fn pretend() -> (Self, mpsc::SyncSender<Event>, UnboundedReceiver<Order>) {
        let (send, events) = mpsc::sync_channel(MAX_EVENTS);
        let (orders, on_order) = unbounded();
        (Self { events, orders, thread: None, closed: Closed::default() }, send, on_order)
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

    /// Starts to end the agent. It is gone when what this returns is over, in a little more than
    /// three seconds at most.
    pub fn close(self) -> Closing {
        self.closed.set();
        self.orders.close_channel();
        Closing(self.thread)
    }

    fn order(&self, order: Order) {
        // It fails only when the agent is gone, which `Event::Closed` tells.
        drop(self.orders.unbounded_send(order));
    }
}

/// An agent that is ending. The program has to wait for it before it ends too, or the agent could go
/// on alone.
#[must_use]
pub struct Closing(Option<JoinHandle<()>>);

impl Closing {
    /// Whether the agent is gone.
    pub fn is_over(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits until the agent is gone.
    pub fn wait(self) {
        if let Some(thread) = self.0 {
            // It fails when the agent was late, and nothing is left to do about it here.
            drop(thread.join());
        }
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
struct Waiting(Arc<Mutex<Questions>>);

#[derive(Default)]
struct Questions {
    /// The last number given.
    last: u64,
    by_number: BTreeMap<u64, Responder<RequestPermissionResponse>>,
    /// Whether the person has stopped the request, so nothing more is put to them.
    is_stopped: bool,
}

impl Waiting {
    fn lock(&self) -> MutexGuard<'_, Questions> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a question and gives its number, or refuses it if the request was stopped.
    fn add(&self, responder: Responder<RequestPermissionResponse>) -> Result<Option<u64>, Error> {
        let mut questions = self.lock();
        if questions.is_stopped {
            drop(questions);
            refuse(responder)?;
            return Ok(None);
        }
        questions.last = questions.last.saturating_add(1);
        let id = questions.last;
        questions.by_number.insert(id, responder);
        Ok(Some(id))
    }

    fn take(&self, id: u64) -> Option<Responder<RequestPermissionResponse>> {
        self.lock().by_number.remove(&id)
    }

    fn start(&self) {
        self.lock().is_stopped = false;
    }

    /// Refuses what waits and, until the next request, whatever comes.
    fn stop(&self) -> Result<(), Error> {
        let mut questions = self.lock();
        questions.is_stopped = true;
        let waiting = std::mem::take(&mut questions.by_number);
        drop(questions);
        waiting.into_values().try_for_each(refuse)
    }
}

fn refuse(responder: Responder<RequestPermissionResponse>) -> Result<(), Error> {
    responder.respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled))
}

async fn talk(
    agent: impl ConnectTo<Client> + 'static,
    root: PathBuf,
    orders: UnboundedReceiver<Order>,
    outbox: &Outbox,
    leaving: oneshot::Sender<()>,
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
                let Some(id) = asked.add(responder)? else { return Ok(()) };
                on_question.send(Event::Question(Question { id, step, answers }));
                let (asked, on_question) = (asked.clone(), on_question.clone());
                connection.spawn(async move {
                    withdrawn.cancelled().await;
                    if let Some(responder) = asked.take(id) {
                        on_question.send(Event::QuestionGone(id));
                        refuse(responder)?;
                    }
                    Ok(())
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(agent, async move |connection: ConnectionTo<Agent>| {
            let driver = Driver { connection, waiting, outbox: outbox.clone() };
            let result = driver.run(root, orders).await;
            drop(leaving);
            result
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
                self.waiting.start();
                let words = vec![ContentBlock::Text(TextContent::new(text))];
                let (outbox, waiting) = (self.outbox.clone(), self.waiting.clone());
                self.connection
                    .send_request(PromptRequest::new(session.clone(), words))
                    .on_receiving_result(async move |result: Result<PromptResponse, Error>| {
                        waiting.stop()?;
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
                self.waiting.stop()?;
                self.connection.send_notification(CancelNotification::new(session.clone()))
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
mod tests;
