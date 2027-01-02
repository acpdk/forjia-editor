//! The page of the agent, with a pretend agent that says what a test wants.

use std::sync::mpsc::SyncSender;

use egui_kittest::kittest::NodeT as _;
use forjia_agent::{Answer, AnswerKind, Order, Question, StepChange, StepState};
use forjia_project::{FlowError, StageState};
use futures::channel::mpsc::UnboundedReceiver;

use super::*;

pub(super) fn question(id: u64, detail: &str) -> Event {
    let answer =
        |id: &str, kind| Answer { id: id.into(), name: format!("{id} of the agent"), kind };
    Event::Question(Question {
        id,
        step: StepChange {
            id: "step".into(),
            title: Some("Edit level 4".into()),
            state: Some(StepState::Waiting),
            shown: None,
            input: Some(detail.into()),
        },
        answers: vec![
            Answer { name: "Allow once".into(), ..answer("once", AnswerKind::Allow) },
            answer("always", AnswerKind::AllowAlways),
            Answer { name: "Reject".into(), ..answer("no", AnswerKind::Refuse) },
        ],
    })
}

/// The page of a pretend agent that is ready.
pub(super) fn window_with_agent(
    language: Language,
) -> (TempDir, Harness<'static, Workspace>, SyncSender<Event>, UnboundedReceiver<Order>) {
    let (folder, mut window) = window_in(language);
    let (session, says, asked) = Session::pretend();
    window.state_mut().chat = Some(Chat::with("Pretend".into(), session));
    window.state_mut().page = Page::Agent;
    says.send(Event::Ready).unwrap();
    hear(&mut window);
    (folder, window, says, asked)
}

/// Takes what the agent says and waits until the buttons work.
pub(super) fn hear(window: &mut Harness<'_, Workspace>) {
    take(window);
    settle(window);
}

fn take(window: &mut Harness<'_, Workspace>) {
    let context = window.ctx.clone();
    window.state_mut().chat.as_mut().unwrap().receive_all(&context);
    window.step();
}

fn settle(window: &mut Harness<'_, Workspace>) {
    window.run_steps(10);
}

fn click_at(window: &mut Harness<'_, Workspace>, place: Pos2) {
    window.hover_at(place);
    window.drag_at(place);
    window.step();
    window.drop_at(place);
    window.step();
}

fn orders(asked: &mut UnboundedReceiver<Order>) -> Vec<Order> {
    std::iter::from_fn(|| asked.try_recv().ok()).collect()
}

fn scroll(window: &mut Harness<'_, Workspace>, place: Pos2, down: f32) {
    window.hover_at(place);
    window.step();
    window.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -down),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    settle(window);
    settle(window);
}

fn is_enabled(window: &Harness<'_, Workspace>, name: &str) -> bool {
    !window.get_by_label(name).accesskit_node().is_disabled()
}

#[test]
fn one_click_or_a_held_key_answers_one_question() {
    let (_folder, mut window, says, mut asked) = window_with_agent(Language::En);
    for id in 1..=4 {
        says.send(question(id, "command: ls")).unwrap();
    }
    hear(&mut window);
    let place = window.get_by_label("Allow").rect().center();
    click_at(&mut window, place);
    click_at(&mut window, place);
    assert_eq!(orders(&mut asked), [Order::Answer(1, "once".into())], "a double click");

    settle(&mut window);
    window.get_by_label("Allow").focus();
    window.step();
    for _ in 0..8 {
        window.key_press(Key::Enter);
        window.step();
    }
    assert_eq!(orders(&mut asked), [Order::Answer(2, "once".into())], "a key that is held");
}

#[test]
fn a_click_that_began_on_another_question_answers_nothing() {
    let (_folder, mut window, says, mut asked) = window_with_agent(Language::En);
    says.send(question(1, "command: ls")).unwrap();
    hear(&mut window);
    let place = window.get_by_label("Allow").rect().center();
    window.hover_at(place);
    window.drag_at(place);
    window.step();
    // The agent takes it back and asks for another thing while the button is down.
    says.send(Event::QuestionGone(1)).unwrap();
    says.send(question(2, "command: rm x")).unwrap();
    hear(&mut window);
    window.drop_at(place);
    settle(&mut window);
    assert_eq!(orders(&mut asked), []);

    click_at(&mut window, place);
    assert_eq!(orders(&mut asked), [Order::Answer(2, "once".into())], "a whole click does");
}

#[test]
fn a_question_that_has_just_appeared_cannot_be_answered_yet() {
    let (_folder, mut window, says, mut asked) = window_with_agent(Language::En);
    says.send(question(1, "command: ls")).unwrap();
    take(&mut window);
    window.run_steps(2);
    let place = window.get_by_label("Allow").rect().center();
    click_at(&mut window, place);
    assert_eq!(orders(&mut asked), []);
}

#[test]
fn a_second_click_on_send_does_not_stop_what_was_sent() {
    let (_folder, mut window, _says, mut asked) = window_with_agent(Language::En);
    let field = window.get_by_role(Role::MultilineTextInput);
    field.focus();
    field.type_text("go");
    settle(&mut window);
    let place = window.get_by_label("Send").rect().center();
    click_at(&mut window, place);
    click_at(&mut window, place);
    assert_eq!(orders(&mut asked), [Order::Ask("go".into())]);
}

#[test]
fn the_person_goes_on_with_the_game_and_keeps_what_they_were_writing() {
    let (_folder, mut window, says, mut asked) = window_with_agent(Language::Es);
    let pointed = Pointed::Task { id: "level-04".into(), title: "Level 4".into() };
    window.state_mut().point_at(pointed.clone());
    let field = window.get_by_role(Role::MultilineTextInput);
    field.focus();
    field.type_text("más corto");
    settle(&mut window);
    let place = window.get_by_label("Seguir con el juego").rect().center();
    click_at(&mut window, place);
    click_at(&mut window, place);
    // ForjIA knows these words, so they are the same in every language.
    assert_eq!(orders(&mut asked), [Order::Ask("Continue the ForjIA run.".into())]);
    window.get_by_label("Continue the ForjIA run.");
    assert_eq!(window.state().pointed, Some(pointed));
    assert!(window.query_by_label("Seguir con el juego").is_none(), "it is working");

    says.send(Event::TurnEnded(forjia_agent::TurnEnd::Done)).unwrap();
    hear(&mut window);
    window.get_by_label("Enviar").click();
    settle(&mut window);
    let sent = orders(&mut asked);
    let [Order::Ask(text)] = &sent[..] else { panic!("one request: {sent:?}") };
    assert!(text.starts_with("más corto") && text.contains("level-04"), "{text}");
}

#[test]
fn a_game_is_gone_on_with_only_when_something_is_missing() {
    let (_folder, mut window, _says, _asked) = window_with_agent(Language::En);
    window.get_by_label("Continue the game");
    let Some(Ok(mut flow)) = window.state().stages.clone() else { unreachable!() };
    flow.stages.iter_mut().for_each(|stage| stage.state = StageState::Passed);
    for stages in [Some(Ok(flow)), Some(Err(FlowError::NotInstalled)), None] {
        window.state_mut().stages = stages;
        window.step();
        assert!(window.query_by_label("Continue the game").is_none());
    }
}

#[test]
fn what_does_not_fit_can_be_allowed_only_after_its_end_was_in_sight() {
    let lines = "- old line\n".repeat(400) + "+ the end";
    let wide = format!("command: ls{}; rm x", " y".repeat(4_000));
    for text in [lines, wide] {
        let (_folder, mut window, says, mut asked) = window_with_agent(Language::En);
        says.send(question(1, &text)).unwrap();
        hear(&mut window);
        let whole = window.get_by_label(text.as_str()).rect();
        assert!(whole.right() <= SIZE.x, "nothing is beyond the side: {whole:?}");
        let place = window.get_by_label("Allow").rect().center();
        assert!(place.y < SIZE.y, "the answers are in the window");
        click_at(&mut window, place);
        assert_eq!(orders(&mut asked), []);
        assert!(!is_enabled(&window, "Allow") && is_enabled(&window, "Refuse"));
        window.get_by_label("Scroll to the end to be able to allow it.");

        let above = place - Vec2::new(0.0, 90.0);
        scroll(&mut window, above, 200.0);
        assert!(!is_enabled(&window, "Allow"), "it is not the end yet");
        scroll(&mut window, above, 1e6);
        let place = window.get_by_label("Allow").rect().center();
        click_at(&mut window, place);
        assert_eq!(orders(&mut asked), [Order::Answer(1, "once".into())]);

        says.send(question(2, &text)).unwrap();
        hear(&mut window);
        assert!(!is_enabled(&window, "Allow"), "the next one starts at its start");
    }
}

#[test]
fn a_long_title_leaves_the_answers_in_the_window_and_has_to_be_read_too() {
    let (_folder, mut window, says, _asked) = window_with_agent(Language::En);
    let Event::Question(mut asks) = question(1, "") else { unreachable!() };
    asks.step.title = Some("echo fine; ".repeat(800));
    says.send(Event::Question(asks)).unwrap();
    hear(&mut window);
    assert!(window.get_by_label("Refuse").rect().bottom() < SIZE.y);
    assert!(window.get_by_label("Close").rect().top() > 0.0);
    assert!(!is_enabled(&window, "Allow"));
}

#[test]
fn letters_that_the_font_lacks_are_told_apart() {
    let (_folder, mut window, says, _asked) = window_with_agent(Language::En);
    says.send(question(1, "command: rm \u{91cd}\u{21b5}\u{f1}")).unwrap();
    hear(&mut window);
    window.get_by_label("command: rm \\u{91cd}\u{21b5}\u{f1}");
}

#[test]
fn an_answer_with_words_of_its_own_shows_them_after_what_it_does() {
    let (_folder, mut window, says, _asked) = window_with_agent(Language::En);
    let Event::Question(mut asks) = question(1, "command: ls") else { unreachable!() };
    let names = ["Yes, and never ask again", "Reject", "Allow once"];
    for (answer, name) in asks.answers.iter_mut().zip(names) {
        answer.name = name.into();
    }
    says.send(Event::Question(asks)).unwrap();
    hear(&mut window);
    for name in ["Allow: Yes, and never ask again", "Always allow: Reject", "Refuse: Allow once"] {
        window.get_by_label(name);
    }
}

/// An agent that starts a program which does not want to end.
#[cfg(unix)]
#[test]
fn an_agent_that_was_closed_before_the_game_is_waited_for_too() {
    let folder = tempfile::tempdir().unwrap();
    let pid = folder.path().join("pid");
    let agent = forjia_agent::Installed {
        name: "Pretend".into(),
        program: "/bin/sh".into(),
        arguments: vec![
            "-c".into(),
            "trap '' TERM; echo $$ > \"$0\"; while true; do sleep 0.1; done".into(),
            pid.display().to_string(),
        ],
        environment: Vec::new(),
    };
    let mut workspace = Workspace::new(folder.path(), Language::En.texts());
    workspace.chat = Some(Chat::start(&agent, folder.path(), &egui::Context::default()));
    let start = std::time::Instant::now();
    while !fs::read_to_string(&pid).is_ok_and(|pid| pid.ends_with('\n')) {
        assert!(start.elapsed().as_secs() < 20, "it has not started");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    workspace.close_chat();
    let closing = workspace.close();
    assert_eq!(closing.len(), 1);
    closing.into_iter().for_each(crate::workspace::Closing::wait);
    let pid = fs::read_to_string(&pid).unwrap();
    let is_there = std::process::Command::new("kill").args(["-0", pid.trim()]).output().unwrap();
    assert!(!is_there.status.success(), "it is still running");
}

#[test]
fn an_agent_gets_the_whole_path_of_a_game_opened_with_a_part_of_it() {
    let workspace = Workspace::new(Path::new("a/game"), Language::En.texts());
    assert!(workspace.root.is_absolute() && workspace.root.ends_with("a/game"));
}

#[test]
fn a_game_with_orders_for_agents_starts_one_only_if_the_person_trusts_it() {
    let (folder, mut window) = window_in(Language::En);
    fs::write(folder.path().join("opencode.json"), "{}").unwrap();
    let agent = forjia_agent::Installed {
        name: "Pretend".into(),
        program: folder.path().join("no-such-program"),
        arguments: Vec::new(),
        environment: Vec::new(),
    };
    let context = window.ctx.clone();
    window.state_mut().receive(News::Agents(vec![agent]), &context);
    window.state_mut().page = Page::Agent;
    window.run();
    for (button, starts) in [("Back", false), ("I trust it, start", true)] {
        window.get_by_label("Pretend").click();
        settle(&mut window);
        assert!(window.state().chat.is_none(), "it asks first");
        window.get_by_label_contains("opencode.json");
        window.get_by_label(button).click();
        window.step();
        window.step();
        assert_eq!(window.state().chat.is_some(), starts);
    }
}

#[test]
fn a_person_asks_and_answers_with_what_the_agent_wants_to_do_in_sight() {
    let (_folder, mut window, says, mut asked) = window_with_agent(Language::Es);
    let field = window.get_by_role(Role::MultilineTextInput);
    field.focus();
    field.type_text("más corto, vale?");
    window.run();
    // The keys of the tools are letters while the person writes.
    assert_eq!(window.state().tool, Tool::Select);
    window.key_press(Key::Enter);
    window.run();
    assert_eq!(asked.try_recv().unwrap(), Order::Ask("más corto, vale?".into()));

    says.send(question(1, "/juego/level-04.json\n- a\n+ b")).unwrap();
    says.send(question(2, "command: rm level-05.json")).unwrap();
    hear(&mut window);
    window.get_by_label("/juego/level-04.json\n- a\n+ b");
    assert!(asked.try_recv().is_err(), "nothing is answered by itself");
    // What reaches further than this time is told in the words of the agent.
    window.get_by_label("Permitir siempre: always of the agent");
    window.get_by_label("Rechazar").click();
    settle(&mut window);
    assert_eq!(asked.try_recv().unwrap(), Order::Answer(1, "no".into()));
    window.get_by_label("command: rm level-05.json");
    window.get_by_label("Parar").click();
    window.run();
    assert_eq!(asked.try_recv().unwrap(), Order::Stop);
    assert!(window.query_by_label("Permitir").is_none());
}

#[test]
fn an_agent_that_closes_says_why_and_leaves_the_conversation() {
    let (_folder, mut window, says, _asked) = window_with_agent(Language::En);
    says.send(Event::Words("Hello".into())).unwrap();
    says.send(Event::Closed(Some("sign in first".into()))).unwrap();
    hear(&mut window);
    window.get_by_label("Hello");
    window.get_by_label("sign in first");
    window.get_by_label("Close").click();
    window.run();
    assert!(window.state().chat.is_none());
}
