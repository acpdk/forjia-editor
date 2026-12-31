//! The window used by a pretend person: a pointer and a keyboard over the example game.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use eframe::egui::{Key, Modifiers, Pos2, Role, Theme, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use forjia_agent::{Answer, AnswerKind, Event, Order, Question, Session, StepChange, StepState};
use forjia_project::{Flow, FlowError, Reader};
use futures::channel::mpsc::UnboundedReceiver;
use tempfile::TempDir;

use crate::agent::Chat;
use crate::editor::{Editor, show_workspace};
use crate::texts::Language;
use crate::theme;
use crate::watch::News;
use crate::workspace::{Page, Tool, Workspace};

const SIZE: Vec2 = Vec2::new(1440.0, 900.0);

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/moss-and-key")
}

/// The example open in a window, with its board in a folder of its own.
fn window() -> (TempDir, Harness<'static, Workspace>) {
    window_in(Language::Es)
}

fn window_in(language: Language) -> (TempDir, Harness<'static, Workspace>) {
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::new(folder.path(), language.texts());
    let mut window =
        Harness::builder().with_size(SIZE).with_context_setup(theme::apply).build_ui_state(
            |ui, workspace| {
                show_workspace(workspace, ui);
            },
            workspace,
        );
    let game = Reader::open(&example()).unwrap().read();
    let flow: Flow = serde_json::from_str(include_str!("window_tests/stages.json")).unwrap();
    let context = window.ctx.clone();
    window.state_mut().receive(News::Game(Box::new(game)), &context);
    window.state_mut().receive(News::Agents(Vec::new()), &context);
    window.state_mut().receive(News::Stages(Ok(flow)), &context);
    window.run();
    (folder, window)
}

fn drag(window: &mut Harness<'_, Workspace>, from: Pos2, to: Pos2) {
    window.drag_at(from);
    window.step();
    for part in [0.25, 0.5, 0.75, 1.0] {
        window.hover_at(from.lerp(to, part));
        window.step();
    }
    window.drop_at(to);
    window.run();
}

fn board_text(folder: &TempDir) -> String {
    fs::read_to_string(folder.path().join(".forjia/board.json")).unwrap()
}

#[test]
fn shows_the_real_state_of_a_game() {
    let (_folder, window) = window();
    for name in ["Niveles", "Diseño", "Falta para pasar: docs/completion.json is missing"] {
        assert!(window.query_all_by_label(name).count() > 0, "{name}");
    }
    // Once in the list and once on the board.
    for name in
        ["Nivel 1, Hecha", "Nivel 2, En revisión", "Nivel 3, En marcha", "Nivel 4, Pendiente"]
    {
        assert_eq!(window.query_all_by_label(name).count(), 2, "{name}");
    }
}

#[test]
fn a_card_goes_where_the_person_drops_it_and_undo_takes_it_back() {
    let (folder, mut window) = window();
    let before = window.state().layout.clone();
    let place = |window: &Harness<'_, Workspace>| {
        let workspace = window.state();
        let card = workspace.layout.cards.iter().find(|card| card.id == "level-04").unwrap();
        workspace.camera.to_screen(card.rect.center())
    };
    let from = place(&window);
    let to = from + Vec2::new(120.0, 45.0);
    drag(&mut window, from, to);
    assert!(place(&window).distance(to) < 1.0, "{:?} is not {to:?}", place(&window));
    assert!(board_text(&folder).contains("level-04"));
    assert_eq!(window.state().chosen.as_deref(), Some("level-04"));
    assert_eq!(window.state().page, Page::Element);

    window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    window.run();
    assert_eq!(window.state().layout, before);
    assert!(!board_text(&folder).contains("level-04"));
}

#[test]
fn the_pencil_draws_from_where_it_was_pressed_and_the_drawing_is_saved() {
    let (folder, mut window) = window();
    window.key_press(Key::P);
    window.run();
    assert_eq!(window.state().tool, Tool::Pencil);
    // Over a card: the pencil draws on it and does not move it.
    let from = Pos2::new(700.0, 200.0);
    let to = Pos2::new(900.0, 420.0);
    drag(&mut window, from, to);
    let workspace = window.state();
    assert!(!board_text(&folder).contains("places"));
    let [stroke] = workspace.board_file.strokes() else { panic!("one stroke") };
    let ends = [stroke.points.first().unwrap(), stroke.points.last().unwrap()]
        .map(|&[x, y]| workspace.camera.to_screen(Pos2::new(x, y)));
    assert!(ends[0].distance(from) < 1.0 && ends[1].distance(to) < 1.0, "{ends:?}");
    assert!(stroke.points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "it never goes back");
}

#[test]
fn the_list_brings_a_task_into_view() {
    let (_folder, mut window) = window();
    // Only the list has it: the board does not reach so far down.
    window.get_by_label("Core loop, Hecha").click();
    window.run();
    let far = window.state().chosen.clone().unwrap();
    let workspace = window.state();
    let card = workspace.layout.cards.iter().find(|card| card.id == far).unwrap();
    let place = workspace.camera.to_screen(card.rect.center());
    assert!(place.y > 100.0 && place.y < SIZE.y - 100.0, "{place:?}");
}

#[test]
fn says_what_is_wrong_and_goes_on() {
    let (folder, mut window) = window();
    fs::create_dir_all(folder.path().join(".forjia")).unwrap();
    fs::write(folder.path().join(".forjia/board.json"), "{").unwrap();
    let context = window.ctx.clone();
    window.state_mut().receive(News::Board, &context);
    window.state_mut().receive(News::Stages(Err(FlowError::NotInstalled)), &context);
    window.run();
    assert!(window.state().board_problem.as_ref().unwrap().starts_with(".forjia/board.json"));
    assert!(window.query_by_label_contains("No se conocen las etapas").is_some());
    let card = window.state().layout.cards[0].rect.center();
    let from = window.state().camera.to_screen(card);
    drag(&mut window, from, from + Vec2::splat(50.0));
    assert_eq!(board_text(&folder), "{", "a broken board is left as it is");
}

#[test]
fn a_folder_that_is_no_game_says_why() {
    let editor = Editor::new("forjia".into(), Language::En.texts());
    let mut window = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(theme::apply)
        .build_ui_state(|ui, editor: &mut Editor| editor.show(ui), editor);
    window.get_by_label("Open the folder of a game…");
    let folder = tempfile::tempdir().unwrap();
    let context = window.ctx.clone();
    window.state_mut().open(folder.path(), &context);
    window.run();
    assert!(window.query_by_label_contains("no game.yaml in this folder").is_some());
}

fn question(id: u64, detail: &str) -> Event {
    let answer =
        |id: &str, kind| Answer { id: id.into(), name: format!("{id} of the agent"), kind };
    Event::Question(Question {
        id,
        step: StepChange {
            id: "step".into(),
            title: Some("Edit level 4".into()),
            state: Some(StepState::Waiting),
            detail: Some(detail.into()),
        },
        answers: vec![
            answer("once", AnswerKind::Allow),
            answer("always", AnswerKind::AllowAlways),
            answer("no", AnswerKind::Refuse),
        ],
    })
}

/// The page of a pretend agent that is ready.
fn window_with_agent(
    language: Language,
) -> (TempDir, Harness<'static, Workspace>, Sender<Event>, UnboundedReceiver<Order>) {
    let (folder, mut window) = window_in(language);
    let (session, says, asked) = Session::pretend();
    window.state_mut().chat = Some(Chat::with("Pretend".into(), session));
    window.state_mut().page = Page::Agent;
    says.send(Event::Ready).unwrap();
    hear(&mut window);
    (folder, window, says, asked)
}

fn hear(window: &mut Harness<'_, Workspace>) {
    window.state_mut().chat.as_mut().unwrap().receive_all();
    window.run();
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
    window.get_by_label("always of the agent");
    window.get_by_label("Rechazar").click();
    window.run();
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

/// Needs a graphics driver, which on a computer without one can be lavapipe.
#[test]
#[ignore = "needs a graphics driver"]
fn draws_the_board_of_the_example_in_both_themes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    fs::create_dir_all(&folder).unwrap();
    for (theme, name) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let (_folder, mut window, says, _asked) = window_with_agent(Language::En);
        window.ctx.set_theme(theme);
        window.state_mut().chat.as_mut().unwrap().talk.ask("Make level 4 shorter.");
        says.send(Event::Words("I will move the exit closer.".into())).unwrap();
        says.send(question(1, "docs/levels/level-04.json\n- \"width\": 48\n+ \"width\": 32"))
            .unwrap();
        hear(&mut window);
        let picture = window.render().unwrap();
        let [r, g, b, _] = theme::colors(&window.ctx).board.to_array();
        let board = picture.pixels().filter(|pixel| pixel.0[..3] == [r, g, b]).count();
        assert!(board > 100_000, "{board} pixels of an empty board");
        picture.save(folder.join(format!("{name}.png"))).unwrap();
    }
}
