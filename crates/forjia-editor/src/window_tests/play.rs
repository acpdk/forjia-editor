//! The buttons that direct a game, with a pretend game that says what a test wants.

use std::sync::mpsc::{Receiver, SyncSender};

use forjia_play::{End, Event, Failure, Order, Place, Proof, Session};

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
    window.state_mut().play.as_mut().unwrap().receive_all();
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
    says.send(Event::At(Place { tick: 0, paused: false })).unwrap();
    hear(&mut window);
    assert!(window.query_by_label("Un tick").is_none(), "it is not paused");
    window.get_by_label("Pausa").click();
    window.run_steps(3);
    assert_eq!(asked.try_recv(), Ok(Order::Pause));
    for (tick, button, order) in [(41, "Un tick", Order::Step), (42, "Seguir", Order::Resume)] {
        says.send(Event::At(Place { tick, paused: true })).unwrap();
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
