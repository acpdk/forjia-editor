//! Every text of the window, in each language. A text that is missing in one does not compile.

use clap::ValueEnum;
use forjia_agent::AnswerKind;
use forjia_project::Status;

/// A language of the window. The files of a game stay in the language ForjIA wrote them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Language {
    /// English.
    En,
    /// Spanish.
    Es,
}

impl Language {
    /// The language of the system, or English when the editor does not have it.
    pub fn of_the_system() -> Self {
        Self::of_locale(&sys_locale::get_locale().unwrap_or_default())
    }

    fn of_locale(locale: &str) -> Self {
        let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("es") { Self::Es } else { Self::En }
    }

    /// Its texts.
    pub fn texts(self) -> &'static Texts {
        match self {
            Self::En => &ENGLISH,
            Self::Es => &SPANISH,
        }
    }
}

/// The texts of one language.
pub struct Texts {
    pub file: &'static str,
    pub edit: &'static str,
    pub view: &'static str,
    pub open_folder: &'static str,
    pub close_game: &'static str,
    pub undo: &'static str,
    pub place_back: &'static str,
    pub show_all: &'static str,
    pub team_panel: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub select: &'static str,
    pub hand: &'static str,
    pub pencil: &'static str,
    pub start: &'static str,
    pub cannot_open: &'static str,
    pub levels: &'static str,
    pub level: &'static str,
    pub team: &'static str,
    pub element: &'static str,
    pub nothing_chosen: &'static str,
    pub working: &'static str,
    pub in_review: &'static str,
    pub can_start: &'static str,
    pub nothing: &'static str,
    pub done_when: &'static str,
    pub needs: &'static str,
    pub sent_back: &'static str,
    pub bot_finishes: &'static str,
    pub bot_fails: &'static str,
    pub bot_has_not_played: &'static str,
    pub missing: &'static str,
    pub stages_unknown: &'static str,
    pub levels_unknown: &'static str,
    pub all_stages: &'static str,
    pub accepted: &'static str,
    pub no_plan: &'static str,
    pub agent: &'static str,
    pub choose_agent: &'static str,
    pub no_agents: &'static str,
    pub starting: &'static str,
    pub idle: &'static str,
    pub agent_closed: &'static str,
    pub close_agent: &'static str,
    pub request: &'static str,
    pub send: &'static str,
    pub go_on: &'static str,
    pub go_on_is_long: &'static str,
    pub stop: &'static str,
    pub asks: &'static str,
    pub cannot_answer: &'static str,
    pub asks_nothing: &'static str,
    pub read_to_the_end: &'static str,
    pub brings_orders: &'static str,
    pub start_anyway: &'static str,
    pub go_back: &'static str,
    pub you: &'static str,
    pub stopped: &'static str,
    pub limit: &'static str,
    pub refused: &'static str,
    pub failed: &'static str,
    pub play: &'static str,
    pub preparing: &'static str,
    pub preparing_is_long: &'static str,
    pub cancel: &'static str,
    pub playing: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub one_tick: &'static str,
    pub close_play: &'static str,
    pub paused_at: &'static str,
    pub click_to_point: &'static str,
    pub nothing_there: &'static str,
    pub ask_about_it: &'static str,
    pub about: &'static str,
    pub forget: &'static str,
    pub pointed_in_game: &'static str,
    pub pointed_on_board: &'static str,
    pub scene: &'static str,
    pub entity: &'static str,
    pub tags: &'static str,
    pub place: &'static str,
    pub behind: &'static str,
    pub task_of_plan: &'static str,
    pub checking: &'static str,
    pub play_same: &'static str,
    pub play_part: &'static str,
    pub play_different: &'static str,
    pub play_unknown: &'static str,
    pub game_failed: &'static str,
    pub no_forjia: &'static str,
    pub old_forjia: &'static str,
    pub stuck: &'static str,
    answers: [&'static str; 4],
    of: &'static str,
    statuses: [&'static str; 8],
    stages: [&'static str; 9],
    phases: [&'static str; 8],
    roles: [&'static str; 9],
    purposes: [&'static str; 6],
}

const STAGES: [&str; 9] =
    ["kickoff", "plan", "design", "fun", "played", "depth", "ending", "delivery", "finished"];
const PHASES: [&str; 8] =
    ["setup", "design", "prototype", "fun-gate", "production", "systems", "polish", "release"];
const ROLES: [&str; 9] =
    ["designer", "programmer", "artist", "audio", "ui", "qa", "reviewer", "guardian", "reader"];
const PURPOSES: [&str; 6] = ["teach", "develop", "twist", "test", "rest", "story"];

impl Texts {
    pub fn status(&self, status: Status) -> &'static str {
        let [todo, doing, review, done, failed, skipped, handoff, unknown] = self.statuses;
        match status {
            Status::Todo => todo,
            Status::Doing => doing,
            Status::Review => review,
            Status::Done => done,
            Status::Failed => failed,
            Status::Skipped => skipped,
            Status::Handoff => handoff,
            Status::Unknown => unknown,
        }
    }

    pub fn answer(&self, kind: AnswerKind) -> &'static str {
        let [allow, allow_always, refuse, refuse_always] = self.answers;
        match kind {
            AnswerKind::Allow => allow,
            AnswerKind::AllowAlways => allow_always,
            AnswerKind::Refuse => refuse,
            AnswerKind::RefuseAlways => refuse_always,
        }
    }

    pub fn stage<'a>(&self, id: &'a str) -> &'a str {
        translated(&STAGES, &self.stages, id)
    }

    pub fn phase<'a>(&self, id: &'a str) -> &'a str {
        translated(&PHASES, &self.phases, id)
    }

    pub fn role<'a>(&self, id: &'a str) -> &'a str {
        translated(&ROLES, &self.roles, id)
    }

    pub fn purpose<'a>(&self, id: &'a str) -> &'a str {
        translated(&PURPOSES, &self.purposes, id)
    }

    /// "3 of 11".
    pub fn part(&self, some: usize, all: usize) -> String {
        format!("{some} {} {all}", self.of)
    }

    /// The name of a task for a person: `level-04` is "Level 4" and `fun-gate` is "Fun gate".
    pub fn task(&self, id: &str) -> String {
        if let Some(number) =
            id.strip_prefix("level-").and_then(|number| number.parse::<u32>().ok())
        {
            return format!("{} {number}", self.level);
        }
        let words = id.replace(['-', '_'], " ");
        let mut letters = words.chars();
        letters.next().map_or(words.clone(), |first| first.to_uppercase().chain(letters).collect())
    }
}

/// The name of something that ForjIA calls `id`; what a newer ForjIA adds keeps its own name.
fn translated<'a>(ids: &[&str], names: &[&'static str], id: &'a str) -> &'a str {
    ids.iter().zip(names).find(|(known, _)| **known == id).map_or(id, |(_, name)| name)
}

static ENGLISH: Texts = Texts {
    file: "File",
    edit: "Edit",
    view: "View",
    open_folder: "Open the folder of a game…",
    close_game: "Close the game",
    undo: "Undo",
    place_back: "Put it back in its place",
    show_all: "Show the whole board",
    team_panel: "Team panel",
    theme_system: "Theme of the system",
    theme_light: "Light theme",
    theme_dark: "Dark theme",
    select: "Select",
    hand: "Move the board",
    pencil: "Draw",
    start: "Open a game made with ForjIA Engine to see its board.",
    cannot_open: "This folder cannot be opened",
    levels: "Levels",
    level: "Level",
    team: "Team",
    element: "Element",
    nothing_chosen: "Choose something on the board to see what it is.",
    working: "Working now",
    in_review: "In review",
    can_start: "Can start",
    nothing: "Nothing",
    done_when: "It is done when",
    needs: "It needs",
    sent_back: "Times sent back",
    bot_finishes: "The bot finishes it",
    bot_fails: "The bot does not finish it",
    bot_has_not_played: "The bot has not proved it yet",
    missing: "Missing to pass",
    stages_unknown: "The stages are not known",
    levels_unknown: "It is not known which levels can be finished",
    all_stages: "Every stage has passed",
    accepted: "tasks finished",
    no_plan: "This game has no plan yet. ForjIA writes it when the kickoff ends.",
    agent: "Agent",
    choose_agent: "Start an agent of this computer. It works in the folder of this game, with your account.",
    no_agents: "There is no agent that the editor knows on this computer. Install one of these and it will appear here:",
    starting: "Starting",
    idle: "Ready",
    agent_closed: "The agent has closed",
    close_agent: "Close",
    request: "Ask for something…",
    send: "Send",
    go_on: "Continue the game",
    go_on_is_long: "The agent goes on with the whole plan, until every stage passes or it needs you.",
    stop: "Stop",
    asks: "The agent asks to do this",
    cannot_answer: "It gives no answer that the editor can explain. Stop it to refuse.",
    asks_nothing: "It does not say what it wants to do, so it can only be refused.",
    read_to_the_end: "Scroll to the end to be able to allow it.",
    brings_orders: "This game brings settings for agents. With them, an agent can run programs and change files without asking you. Start it only if you trust who made the game.",
    start_anyway: "I trust it, start",
    go_back: "Back",
    you: "You",
    stopped: "Stopped",
    limit: "The agent reached a limit of its own",
    refused: "The agent did not want to do it",
    failed: "It failed",
    play: "Play",
    preparing: "Getting the game ready",
    preparing_is_long: "The first time it compiles the whole game, which takes some minutes.",
    cancel: "Cancel",
    playing: "Playing in its own window",
    pause: "Pause",
    resume: "Resume",
    one_tick: "One tick",
    close_play: "Close",
    paused_at: "Paused at tick",
    click_to_point: "Click on the game to point at something",
    nothing_there: "There is nothing there",
    ask_about_it: "Ask for a change about it",
    about: "About",
    forget: "Remove",
    pointed_in_game: "I pointed at this in the game:",
    pointed_on_board: "I pointed at this on the board:",
    scene: "scene",
    entity: "entity",
    tags: "tags",
    place: "place clicked, in metres",
    behind: "also there",
    task_of_plan: "task of the plan",
    checking: "Repeating what you played",
    play_same: "Saved. Repeated from its file, it ends the same",
    play_part: "Saved up to tick",
    play_different: "Saved, but repeated from its file it ends in another way: its rules depend on something else, or the game changed while you played",
    play_unknown: "Saved, but it could not be repeated.",
    game_failed: "The game failed",
    no_forjia: "The forjia command is not on this computer",
    old_forjia: "This version of ForjIA cannot open a game from the editor; update it",
    stuck: "The game did not close, so the editor stopped it and what you played is lost",
    answers: ["Allow", "Always allow", "Refuse", "Always refuse"],
    of: "of",
    statuses: [
        "Not started",
        "Working",
        "In review",
        "Done",
        "Failed",
        "Left out",
        "For you",
        "Unknown state",
    ],
    stages: [
        "Kickoff", "Plan", "Design", "Fun", "Played", "Depth", "Ending", "Delivery", "Finished",
    ],
    phases: [
        "Setup",
        "Design",
        "Prototype",
        "Fun gate",
        "Production",
        "Systems",
        "Polish",
        "Release",
    ],
    roles: [
        "Design",
        "Programming",
        "Art",
        "Audio",
        "Interface",
        "Testing",
        "Review",
        "Guardian",
        "Reading",
    ],
    purposes: ["Teaches", "Develops", "Twist", "Test", "Rest", "Story"],
};

static SPANISH: Texts = Texts {
    file: "Archivo",
    edit: "Editar",
    view: "Ver",
    open_folder: "Abrir la carpeta de un juego…",
    close_game: "Cerrar el juego",
    undo: "Deshacer",
    place_back: "Devolver a su sitio",
    show_all: "Ver el tablero entero",
    team_panel: "Panel del equipo",
    theme_system: "Tema del sistema",
    theme_light: "Tema claro",
    theme_dark: "Tema oscuro",
    select: "Seleccionar",
    hand: "Mover el tablero",
    pencil: "Dibujar",
    start: "Abre un juego hecho con ForjIA Engine para ver su tablero.",
    cannot_open: "Esta carpeta no se puede abrir",
    levels: "Niveles",
    level: "Nivel",
    team: "Equipo",
    element: "Elemento",
    nothing_chosen: "Elige algo del tablero para ver qué es.",
    working: "En marcha",
    in_review: "En revisión",
    can_start: "Puede empezar",
    nothing: "Nada",
    done_when: "Está hecho cuando",
    needs: "Necesita",
    sent_back: "Veces devuelta",
    bot_finishes: "El bot lo termina",
    bot_fails: "El bot no lo termina",
    bot_has_not_played: "El bot aún no lo ha probado",
    missing: "Falta para pasar",
    stages_unknown: "No se conocen las etapas",
    levels_unknown: "No se sabe qué niveles se pueden terminar",
    all_stages: "Todas las etapas están pasadas",
    accepted: "tareas terminadas",
    no_plan: "Este juego aún no tiene plan. ForjIA lo escribe al acabar el arranque.",
    agent: "Agente",
    choose_agent: "Inicia un agente de este ordenador. Trabaja en la carpeta de este juego, con tu cuenta.",
    no_agents: "En este ordenador no hay ningún agente que el editor conozca. Instala uno de estos y aparecerá aquí:",
    starting: "Arrancando",
    idle: "Listo",
    agent_closed: "El agente se ha cerrado",
    close_agent: "Cerrar",
    request: "Pide algo…",
    send: "Enviar",
    go_on: "Seguir con el juego",
    go_on_is_long: "El agente sigue con todo el plan, hasta pasar todas las etapas o necesitarte.",
    stop: "Parar",
    asks: "El agente pide hacer esto",
    cannot_answer: "No da ninguna respuesta que el editor sepa explicar. Páralo para rechazarlo.",
    asks_nothing: "No dice qué quiere hacer, así que solo se puede rechazar.",
    read_to_the_end: "Baja hasta el final para poder permitirlo.",
    brings_orders: "Este juego trae ajustes para agentes. Con ellos, un agente puede ejecutar programas y cambiar archivos sin preguntarte. Inícialo solo si te fías de quien hizo el juego.",
    start_anyway: "Me fío, iniciar",
    go_back: "Volver",
    you: "Tú",
    stopped: "Parado",
    limit: "El agente ha llegado a un límite suyo",
    refused: "El agente no ha querido hacerlo",
    failed: "Ha fallado",
    play: "Jugar",
    preparing: "Preparando el juego",
    preparing_is_long: "La primera vez compila el juego entero, y eso tarda unos minutos.",
    cancel: "Cancelar",
    playing: "Jugando en su propia ventana",
    pause: "Pausa",
    resume: "Seguir",
    one_tick: "Un tick",
    close_play: "Cerrar",
    paused_at: "En pausa en el tick",
    click_to_point: "Haz clic en el juego para señalar algo",
    nothing_there: "Ahí no hay nada",
    ask_about_it: "Pedir un cambio sobre esto",
    about: "Sobre",
    forget: "Quitar",
    pointed_in_game: "He señalado esto en el juego:",
    pointed_on_board: "He señalado esto en el tablero:",
    scene: "escena",
    entity: "entidad",
    tags: "etiquetas",
    place: "lugar del clic, en metros",
    behind: "también ahí",
    task_of_plan: "tarea del plan",
    checking: "Repitiendo lo que has jugado",
    play_same: "Guardada. Repetida desde su archivo, acaba igual",
    play_part: "Guardada hasta el tick",
    play_different: "Guardada, pero repetida desde su archivo acaba de otra forma: sus reglas dependen de algo más, o el juego ha cambiado mientras jugabas",
    play_unknown: "Guardada, pero no se ha podido repetir.",
    game_failed: "El juego ha fallado",
    no_forjia: "El programa forjia no está en este ordenador",
    old_forjia: "Esta versión de ForjIA no sabe abrir un juego desde el editor; actualízala",
    stuck: "El juego no se cerraba, así que el editor lo ha parado y lo que has jugado se ha perdido",
    answers: ["Permitir", "Permitir siempre", "Rechazar", "Rechazar siempre"],
    of: "de",
    statuses: [
        "Pendiente",
        "En marcha",
        "En revisión",
        "Hecha",
        "Fallida",
        "Descartada",
        "Para ti",
        "Estado desconocido",
    ],
    stages: [
        "Arranque",
        "Plan",
        "Diseño",
        "Diversión",
        "Jugado",
        "Profundidad",
        "Final",
        "Entrega",
        "Terminado",
    ],
    phases: [
        "Preparación",
        "Diseño",
        "Prototipo",
        "Prueba de diversión",
        "Producción",
        "Sistemas",
        "Pulido",
        "Lanzamiento",
    ],
    roles: [
        "Diseño",
        "Programación",
        "Arte",
        "Audio",
        "Interfaz",
        "Pruebas",
        "Revisión",
        "Guardián",
        "Lectura",
    ],
    purposes: ["Enseña", "Desarrolla", "Giro", "Prueba", "Descanso", "Historia"],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_language_of_the_system() {
        for (locale, language) in [
            ("es-ES", Language::Es),
            ("es", Language::Es),
            ("ES_mx.UTF-8", Language::Es),
            ("en-GB", Language::En),
            ("est", Language::En),
            ("", Language::En),
        ] {
            assert_eq!(Language::of_locale(locale), language, "{locale}");
        }
    }

    #[test]
    fn names_what_forjia_calls_by_an_id() {
        let texts = Language::Es.texts();
        assert_eq!(texts.task("level-04"), "Nivel 4");
        assert_eq!(texts.task("level-progression"), "Level progression");
        assert_eq!(texts.task(""), "");
        assert_eq!(texts.stage("played"), "Jugado");
        assert_eq!(texts.stage("a-new-stage"), "a-new-stage");
    }
}
