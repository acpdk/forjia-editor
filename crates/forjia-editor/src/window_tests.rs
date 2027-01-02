//! The window used by a pretend person: a pointer and a keyboard over the example game.

use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Key, Modifiers, Pos2, Role, Theme, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use forjia_agent::{Event, Session};
use forjia_project::{Flow, FlowError, LevelState, Reader, Status, Verdict};
use tempfile::TempDir;

use crate::agent::Chat;
use crate::card::level_state;
use crate::editor::{Editor, show_workspace};
use crate::pointed::Pointed;
use crate::texts::Language;
use crate::theme;
use crate::watch::News;
use crate::workspace::{Page, Tool, Workspace};

mod agent;
mod play;

use agent::{hear, question, window_with_agent};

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
    let mut window = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(0.1)
        .with_context_setup(theme::apply)
        .build_ui_state(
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
fn a_level_has_the_verdict_of_forjia_and_none_when_it_gives_none() {
    let (_folder, mut window) = window();
    let shows = |window: &Harness<'_, Workspace>, text: &str| {
        window.query_by_label_contains(text).is_some()
    };
    // The files of the example say that the bot finished level 1. Only ForjIA decides it.
    for (level, state, text) in [
        ("level-01", LevelState::Passed, "El bot lo termina (5.0 s)"),
        ("level-01", LevelState::Failed, "El bot no lo termina (5.0 s)"),
        ("level-03", LevelState::Failed, "El bot no lo termina: stuck: no way to the goal"),
        ("level-04", LevelState::Unplayed, "El bot aún no lo ha probado: never run"),
    ] {
        let Some(Ok(flow)) = &mut window.state_mut().stages else { unreachable!() };
        let verdicts = flow.levels.as_mut().unwrap();
        verdicts.iter_mut().find(|verdict| verdict.id == level).unwrap().state = state;
        window.state_mut().choose(level);
        window.run();
        assert!(shows(&window, text), "{text}");
    }
    let Some(Ok(flow)) = &mut window.state_mut().stages else { unreachable!() };
    flow.levels = None;
    flow.levels_problem = Some("a.json is broken".into());
    for level in ["level-01", "level-03"] {
        window.state_mut().choose(level);
        window.run();
        assert!(!shows(&window, "El bot"), "{level}");
    }
    assert!(shows(&window, "No se sabe qué niveles se pueden terminar. a.json is broken"));
}

#[test]
fn the_card_of_a_level_says_what_forjia_proved() {
    let (texts, verdict) = (Language::En.texts(), |state| Verdict {
        id: "level-01".into(),
        state,
        reason: String::new(),
        seconds: Some(5.0),
    });
    for (state, task, mark, text) in [
        (Some(LevelState::Passed), Status::Done, Status::Done, "The bot finishes it (5.0 s)"),
        (Some(LevelState::Passed), Status::Doing, Status::Doing, "Working"),
        (
            Some(LevelState::Failed),
            Status::Done,
            Status::Failed,
            "The bot does not finish it (5.0 s)",
        ),
        (Some(LevelState::Unplayed), Status::Done, Status::Done, "Done"),
        (None, Status::Done, Status::Done, "Done"),
    ] {
        let verdict = state.map(verdict);
        assert_eq!(level_state(verdict.as_ref(), task, texts), (mark, text.to_owned()));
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
