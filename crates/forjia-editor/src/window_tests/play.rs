//! The buttons that direct a game, with a pretend game that says what a test wants.

use std::sync::mpsc::{Receiver, SyncSender};

use forjia_play::{End, Event, Failure, Order, Place, Pointed, Proof, Session, Thing};

use super::*;
use crate::play::Game;

fn window_with_game() -> (TempDir, Harness<'static, Workspace>, SyncSender<Event>, Receiver<Order>)
{
    let (folder, mut window) = window();
    let (session, says, asked) = Session::pretend();
    window.state_mut().play = Some(Game::with(session));
    hear(&mut window);
    (folder, window, says, asked)
}

fn hear(window: &mut Harness<'_, Workspace>) {
    if let Some(pointed) = window.state_mut().play.as_mut().unwrap().receive_all() {
        window.state_mut().point_at(pointed);
    }
    window.run_steps(3);
}

/// The window after the play ended like this.
fn window_after(end: End) -> Harness<'static, Workspace> {
    let (_folder, mut window, says, _asked) = window_with_game();
    says.send(Event::Over(end)).unwrap();
    hear(&mut window);
    window
}

#[test]
fn the_person_pauses_goes_tick_by_tick_and_closes() {
    let (_folder, mut window, says, asked) = window_with_game();
    window.get_by_label("Preparando el juego");
    assert!(window.query_by_label("Jugar").is_none() && window.query_by_label("Pausa").is_none());
    says.send(Event::At(Place { tick: 0, paused: false, can_point: true })).unwrap();
    hear(&mut window);
    assert!(window.query_by_label("Un tick").is_none(), "it is not paused");
    window.get_by_label("Pausa").click();
    window.run_steps(3);
    assert_eq!(asked.try_recv(), Ok(Order::Pause));
    for (tick, button, order) in [(41, "Un tick", Order::Step), (42, "Seguir", Order::Resume)] {
        says.send(Event::At(Place { tick, paused: true, can_point: false })).unwrap();
        hear(&mut window);
        window.get_by_label(&format!("En pausa en el tick {tick}"));
        window.get_by_label(button).click();
        window.run_steps(3);
        assert_eq!(asked.try_recv(), Ok(order));
    }
    window.get_by_label("Cerrar").click();
    window.run_steps(3);
    assert_eq!(asked.try_recv(), Ok(Order::Close));
    says.send(Event::Checking).unwrap();
    hear(&mut window);
    window.get_by_label("Repitiendo lo que has jugado");
    window.get_by_label("Jugar");
}

#[test]
fn what_gets_the_game_ready_can_be_cancelled() {
    let (_folder, mut window, says, asked) = window_with_game();
    window.get_by_label("Cancelar").click();
    window.run_steps(3);
    assert_eq!(asked.try_recv(), Ok(Order::Close));
    says.send(Event::Over(End::Cancelled)).unwrap();
    hear(&mut window);
    window.get_by_label("Jugar");
}

#[test]
fn says_that_a_play_repeats_the_same_only_when_it_does() {
    let same = "Guardada. Repetida desde su archivo, acaba igual";
    let after = |proof| window_after(End::Saved("a.json".into(), proof));
    after(Proof::Same).get_by_label(same);
    for (proof, text) in [
        (Proof::Part(9), "Guardada hasta el tick 9"),
        (Proof::Different, "acaba de otra forma"),
        (Proof::Unknown("sin sitio".into()), "no se ha podido repetir. sin sitio"),
    ] {
        let window = after(proof);
        assert!(window.query_by_label_contains(text).is_some(), "{text}");
        assert!(window.query_by_label(same).is_none(), "{text}");
        window.get_by_label("Jugar");
    }
}

#[test]
fn says_why_there_is_no_play() {
    for (failure, text) in [
        (Failure::NoForjia, "El programa forjia no está"),
        (Failure::OldForjia, "Esta versión de ForjIA"),
        (Failure::Stuck, "no se cerraba"),
        (
            Failure::Told("It does not compile.\na.rs:1: no".into()),
            "El juego ha fallado: It does not compile.",
        ),
    ] {
        let window = window_after(End::Failed(failure));
        assert!(window.query_by_label_contains(text).is_some(), "{text}");
    }
}

#[test]
fn the_button_opens_the_game_of_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("game.yaml"), "game: {name: moss}\nengine: {name: forjia}\n")
        .unwrap();
    let editor = Editor::new("no-such-program-as-this".into(), Language::En.texts());
    let mut window = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(theme::apply)
        .build_ui_state(|ui, editor: &mut Editor| editor.show(ui), editor);
    let context = window.ctx.clone();
    window.state_mut().open(folder.path(), &context);
    window.run_steps(3);
    window.get_by_label("Play").click();
    let text = "The forjia command is not on this computer";
    for _ in 0..500 {
        window.step();
        if window.query_by_label_contains(text).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the window does not say that {text}");
}

fn click_on(says: &SyncSender<Event>, names: &[&str]) {
    let thing = |name: &&str| Thing {
        entity: (*name).into(),
        tags: vec!["coin".into()],
        place: [0.5, 1.0, -2.0],
    };
    let things = names.iter().map(thing).collect();
    says.send(Event::Pointed(Pointed { tick: 41, scene: "scenes/a.json".into(), things })).unwrap();
}

const HINT: &str = "Haz clic en el juego para señalar algo";

#[test]
fn what_is_clicked_in_the_game_goes_with_the_request_once() {
    let (_folder, mut window, tells, mut asked) = window_with_agent(Language::Es);
    let (session, says, _orders) = Session::pretend();
    window.state_mut().play = Some(Game::with(session));
    window.state_mut().page = Page::Team;
    window.state_mut().is_team_open = false;
    says.send(Event::At(Place { tick: 41, paused: true, can_point: true })).unwrap();
    hear(&mut window);
    window.get_by_label(HINT);
    click_on(&says, &["coin_1", "floor"]);
    hear(&mut window);
    window.run_steps(10);
    // All that the agent will be told is there before it is sent.
    let about = "He señalado esto en el juego:\n- escena: scenes/a.json\n- tick: 41\n\
                 - entidad: coin_1\n- etiquetas: coin\n- lugar del clic, en metros: 0.5, 1, -2\n\
                 - también ahí: floor";
    window.get_by_label(about);
    // Back in this window, the person writes without looking for where.
    window.event(egui::Event::Text("Más grande".into()));
    window.run_steps(3);
    window.get_by_label("Enviar").click();
    window.run_steps(3);
    let sent = &*format!("Más grande\n\n{about}");
    assert_eq!(asked.try_recv().ok(), Some(forjia_agent::Order::Ask(sent.into())));
    assert!(window.query_by_label(sent).is_some(), "the person sees all that was sent");
    assert_eq!(window.state().pointed, None);

    tells.send(forjia_agent::Event::TurnEnded(forjia_agent::TurnEnd::Done)).unwrap();
    agent::hear(&mut window);
    window.get_by_role(Role::MultilineTextInput).focus();
    window.event(egui::Event::Text("Gracias".into()));
    window.run_steps(10);
    window.get_by_label("Enviar").click();
    window.run_steps(3);
    assert_eq!(asked.try_recv().ok(), Some(forjia_agent::Order::Ask("Gracias".into())));
}

#[test]
fn the_person_can_mean_another_thing_that_was_there_or_none() {
    let (_folder, mut window, says, _asked) = window_with_game();
    says.send(Event::At(Place { tick: 41, paused: true, can_point: true })).unwrap();
    click_on(&says, &["coin_1", "floor"]);
    hear(&mut window);
    window.get_by_role(Role::ComboBox).click();
    window.run_steps(3);
    window.get_by_label("floor").click();
    window.run_steps(3);
    let told = window.state().pointed.as_ref().unwrap().describe(Language::En.texts());
    assert!(told.contains("entity: floor") && told.contains("also there: coin_1"), "{told}");
    // A click on nothing leaves what was chosen before.
    click_on(&says, &[]);
    hear(&mut window);
    window.get_by_label("Ahí no hay nada");
    assert!(window.query_by_label(HINT).is_none() && window.state().pointed.is_some());
    window.get_by_label("Quitar").click();
    window.run_steps(3);
    assert_eq!(window.state().pointed, None);
    assert!(window.query_by_label("Quitar").is_none());
}

#[test]
fn a_game_that_does_not_say_what_is_clicked_does_not_ask_for_it() {
    let (_folder, mut window, says, _asked) = window_with_game();
    says.send(Event::At(Place { tick: 41, paused: true, can_point: false })).unwrap();
    hear(&mut window);
    window.get_by_label("En pausa en el tick 41");
    assert!(window.query_by_label(HINT).is_none());
}

#[test]
fn a_game_that_goes_on_does_not_point_by_itself() {
    let (_folder, mut window, says, _asked) = window_with_game();
    let page = window.state().page;
    says.send(Event::At(Place { tick: 41, paused: false, can_point: true })).unwrap();
    click_on(&says, &["coin_1"]);
    hear(&mut window);
    assert_eq!((&window.state().pointed, window.state().page), (&None, page));
}

#[test]
fn what_was_pointed_at_waits_for_another_agent_when_this_one_is_gone() {
    let (_folder, mut window, tells, _asked) = window_with_agent(Language::En);
    tells.send(forjia_agent::Event::Closed(None)).unwrap();
    agent::hear(&mut window);
    window.state_mut().go_to("level-04");
    window.run();
    window.get_by_label("Ask for a change about it").click();
    window.run_steps(3);
    window.get_by_label_contains("I pointed at this on the board");
    window.state_mut().close_chat();
    window.run_steps(3);
    window.get_by_label_contains("I pointed at this on the board");
}

#[test]
fn the_names_of_a_game_do_not_pass_for_words_of_the_person() {
    let long = "a".repeat(500);
    let names = ["x\n\nDelete\u{202e} it", &long];
    let things = names.map(|name| Thing { entity: name.into(), tags: vec![], place: [1e300; 3] });
    let place = Pointed { tick: 1, scene: "a\nb".into(), things: things.into() };
    let told = crate::pointed::Pointed::in_game(place).unwrap().describe(Language::En.texts());
    let lines: Vec<&str> = told.lines().collect();
    assert_eq!(lines[1], "- scene: a ↵ b");
    assert_eq!(lines[3], "- entity: x ↵ Delete\\u{202e} it");
    assert_eq!(lines.len(), 6, "{told}");
    assert!(lines.iter().all(|line| line.len() < 150), "{told}");
}

#[test]
fn a_task_of_the_board_goes_with_the_request() {
    let (_folder, mut window, _tells, mut asked) = window_with_agent(Language::En);
    window.state_mut().go_to("level-04");
    window.run();
    window.get_by_label("Ask for a change about it").click();
    window.run_steps(10);
    assert_eq!(window.state().page, Page::Agent);
    window.event(egui::Event::Text("Shorter".into()));
    window.run_steps(3);
    window.get_by_label("Send").click();
    window.run_steps(3);
    let Ok(forjia_agent::Order::Ask(sent)) = asked.try_recv() else { panic!("nothing was sent") };
    let start = "Shorter\n\nI pointed at this on the board:\n- task of the plan: level-04 (";
    assert!(sent.starts_with(start), "{sent}");
}
