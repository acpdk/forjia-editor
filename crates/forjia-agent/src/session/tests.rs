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
    let session =
        Session::start_with(careful_agent(), &std::env::temp_dir(), || {}, Closed::default());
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

/// A program that starts a conversation and then does what `rest` says, in Python.
#[cfg(unix)]
fn scripted(rest: &str, folder: &Path) -> Session {
    let script = format!(
        "import sys, json, os, time, signal, subprocess\n\
             def send(m): sys.stdout.write(json.dumps(dict(m, jsonrpc='2.0')) + '\\n'); \
             sys.stdout.flush()\n\
             def hear(): return json.loads(sys.stdin.readline())\n\
             open('pid', 'w').write(str(os.getpid()) + '\\n')\n\
             send({{'id': hear()['id'], 'result': {{'protocolVersion': 1}}}})\n\
             send({{'id': hear()['id'], 'result': {{'sessionId': 's'}}}})\n{rest}"
    );
    let script = format!("cd {}; exec python3 -I -c \"$0\"", folder.display()) + "\u{0}" + &script;
    let (shell, script) = script.split_once('\u{0}').unwrap();
    let session = Session::start(program("/bin/sh", &["-c", shell, script]), folder, || {});
    assert_eq!(next(&session), Event::Ready);
    session
}

#[cfg(unix)]
fn has_ended(pid: &str) -> bool {
    !std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn an_agent_has_time_to_leave_and_no_more() {
    let leaves = |closed: &Closed| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| closed.leave_if_late())).is_err()
    };
    let (session, _says, _asked) = Session::pretend();
    let closed = session.closed.clone();
    assert!(!leaves(&closed) && closed.0.get().is_none(), "nobody has closed it");
    assert!(session.close().is_over(), "it had no program");
    assert!(!leaves(&closed) && closed.0.get().is_some(), "it has its time");
    let before = Instant::now().checked_sub(TIME_TO_LEAVE).unwrap();
    assert!(leaves(&Closed(Arc::new(before.into()))));
}

#[cfg(unix)]
#[test]
fn an_agent_that_leaves_is_over_and_waiting_lasts_until_then() {
    let folder = tempfile::tempdir().unwrap();
    let closing = scripted("sys.stdin.read()\ntime.sleep(0.5)", folder.path()).close();
    assert!(!closing.is_over());
    let start = Instant::now();
    while !closing.is_over() {
        assert!(start.elapsed() < LONG);
        thread::sleep(Duration::from_millis(10));
    }
    let folder = tempfile::tempdir().unwrap();
    let start = Instant::now();
    scripted("sys.stdin.read()\ntime.sleep(0.5)", folder.path()).close().wait();
    assert!(start.elapsed() >= Duration::from_millis(500));
}

#[cfg(unix)]
#[test]
fn closing_ends_an_agent_that_does_not_listen_or_does_not_stop_talking() {
    for rest in [
        "signal.signal(signal.SIGTERM, signal.SIG_IGN)\ntime.sleep(60)",
        "hear()\nm = {'method': 'session/update', 'params': {'sessionId': 's', 'update': \
             {'sessionUpdate': 'agent_message_chunk', 'content': {'type': 'text', 'text': 'a'}}}}\n\
             lines = (json.dumps(dict(m, jsonrpc='2.0')) + '\\n').encode() * 500\nwhile True: os.write(1, lines)",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let session = scripted(rest, folder.path());
        let pid = std::fs::read_to_string(folder.path().join("pid")).unwrap();
        // More than what fits between two programs, so it can never be written whole.
        session.ask(&"x".repeat(1_000_000));
        thread::sleep(Duration::from_millis(500));
        let start = std::time::Instant::now();
        let closing = session.close();
        assert!(!closing.is_over(), "it does not leave at once");
        closing.wait();
        assert!(start.elapsed() < TIME_TO_LEAVE * 2, "{:?} {rest}", start.elapsed());
        while !has_ended(pid.trim()) {
            assert!(start.elapsed() < LONG, "it is still running");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(unix)]
#[test]
fn what_is_asked_after_stopping_is_refused_without_the_person() {
    let folder = tempfile::tempdir().unwrap();
    let rest = "prompt = hear()['id']\nhear()\n\
            send({'id': 9, 'method': 'session/request_permission', 'params': {'sessionId': 's', \
            'toolCall': {'toolCallId': 't', 'title': 'Delete everything'}, \
            'options': [{'optionId': 'yes', 'name': 'Allow', 'kind': 'allow_once'}]}})\n\
            open('answer', 'w').write(hear()['result']['outcome']['outcome'])\n\
            send({'id': prompt, 'result': {'stopReason': 'cancelled'}})\nhear()";
    let session = scripted(rest, folder.path());
    session.ask("go");
    session.stop();
    assert_eq!(next(&session), Event::TurnEnded(TurnEnd::Stopped));
    let answer = std::fs::read_to_string(folder.path().join("answer")).unwrap();
    assert_eq!(answer, "cancelled");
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
fn every_agent_is_told_that_each_message_is_one_request() {
    let mut agent =
        program("/bin/sh", &["-c", "echo one=$FORJIA_ONE_REQUEST own=$OWN >&2; exit 3"]);
    agent.environment = vec![("OWN".into(), "kept".into())];
    let session = Session::start(agent, &std::env::temp_dir(), || {});
    let Event::Closed(Some(why)) = next(&session) else { panic!("a reason") };
    assert!(why.contains("one=1 own=kept"), "{why}");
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
    session.close().wait();
    while !has_ended(&child) {
        assert!(start.elapsed() < LONG, "what the agent started is still running");
        thread::sleep(Duration::from_millis(10));
    }
}
