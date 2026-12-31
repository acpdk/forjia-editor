//! The task plan that ForjIA keeps in `.forjia/plan.json`.

use std::collections::BTreeSet;

use serde::Deserialize;

/// Tasks a plan may have. The largest that ForjIA writes today has fewer than 200.
const MAX_TASKS: usize = 2_000;

/// Where a task stands.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Nobody has started it.
    #[default]
    Todo,
    /// An agent works on it now.
    Doing,
    /// Built, and waiting for a reviewer.
    Review,
    /// Accepted by its review.
    Done,
    /// Given up after its rounds of review.
    Failed,
    /// Left out on purpose.
    Skipped,
    /// Left for the person.
    Handoff,
    /// A status that a newer ForjIA writes and this editor does not know.
    #[serde(other)]
    Unknown,
}

impl Status {
    /// Whether nothing is left to do, as ForjIA counts it.
    #[must_use]
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Skipped | Self::Handoff)
    }
}

/// One task of the plan.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Task {
    /// Name of the task, unique in the plan.
    pub id: String,
    /// What the task delivers.
    #[serde(default)]
    pub title: String,
    /// Phase it belongs to, such as `design` or `production`.
    #[serde(default)]
    pub phase: String,
    /// Who does it, such as `programmer` or `artist`.
    #[serde(default)]
    pub role: String,
    /// Where it stands.
    #[serde(default)]
    pub status: Status,
    /// Tasks that must finish first.
    #[serde(default)]
    pub depends: Vec<String>,
    /// What its review checks.
    #[serde(default)]
    pub accept: Vec<String>,
    /// Rounds of review that sent it back.
    #[serde(default)]
    pub attempts: u32,
}

/// The whole plan, with its tasks in the order ForjIA wrote them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Plan {
    /// Phases in order.
    #[serde(default)]
    pub phases: Vec<String>,
    /// Every task.
    #[serde(default)]
    pub tasks: Vec<Task>,
}

impl Plan {
    /// Why the plan cannot be shown, if it cannot.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.tasks.len() > MAX_TASKS {
            return Some(format!("{} tasks, over the limit of {MAX_TASKS}", self.tasks.len()));
        }
        let mut ids = BTreeSet::new();
        let repeated = self.tasks.iter().find(|task| !ids.insert(task.id.as_str()))?;
        Some(format!("the task `{}` is there twice", repeated.id))
    }

    /// The task with this id.
    #[must_use]
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// Tasks with this status, in the order of the plan.
    pub fn with_status(&self, status: Status) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(move |task| task.status == status)
    }

    /// Tasks that can start now: not started, and everything they need is finished.
    #[must_use]
    pub fn ready(&self) -> Vec<&Task> {
        let finished: BTreeSet<&str> = self
            .tasks
            .iter()
            .filter(|task| task.status.is_finished())
            .map(|task| task.id.as_str())
            .collect();
        self.with_status(Status::Todo)
            .filter(|task| task.depends.iter().all(|need| finished.contains(need.as_str())))
            .collect()
    }

    /// Phases that have tasks: first those the plan names, then any other in order of appearance.
    #[must_use]
    pub fn used_phases(&self) -> Vec<&str> {
        let used = self.tasks.iter().map(|task| task.phase.as_str());
        let mut found: Vec<&str> = Vec::new();
        for phase in self.phases.iter().map(String::as_str).chain(used.clone()) {
            if !found.contains(&phase) && used.clone().any(|name| name == phase) {
                found.push(phase);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(tasks: &str) -> Plan {
        serde_json::from_str(&format!(r#"{{"phases": ["design", "release"], "tasks": [{tasks}]}}"#))
            .unwrap()
    }

    #[test]
    fn a_task_can_start_when_everything_it_needs_is_finished() {
        let plan = plan(
            r#"{"id": "a", "status": "done"}, {"id": "b", "status": "skipped"},
               {"id": "c", "status": "review"}, {"id": "d", "depends": ["a", "b"]},
               {"id": "e", "depends": ["a", "c"]}, {"id": "f", "depends": ["gone"]}"#,
        );
        let ready: Vec<&str> = plan.ready().iter().map(|task| task.id.as_str()).collect();
        assert_eq!(ready, ["d"]);
        assert_eq!(plan.task("c").unwrap().status, Status::Review);
        assert_eq!(plan.task("gone"), None);
    }

    #[test]
    fn a_status_of_a_newer_forjia_does_not_hide_the_plan() {
        let plan = plan(r#"{"id": "a", "status": "paused", "new_field": 3}"#);
        assert_eq!(plan.tasks[0].status, Status::Unknown);
        assert!(!plan.tasks[0].status.is_finished());
    }

    #[test]
    fn phases_keep_the_order_of_the_plan_and_those_without_tasks_are_left_out() {
        let plan = plan(r#"{"id": "a", "phase": "extra"}, {"id": "b", "phase": "design"}"#);
        assert_eq!(plan.used_phases(), ["design", "extra"]);
    }

    #[test]
    fn a_plan_with_the_same_task_twice_or_too_many_is_refused() {
        assert_eq!(plan(r#"{"id": "a"}, {"id": "b"}"#).problem(), None);
        assert!(plan(r#"{"id": "a"}, {"id": "a"}"#).problem().unwrap().contains("twice"));
        let many = |count: usize| {
            let tasks: Vec<String> = (0..count).map(|id| format!(r#"{{"id": "{id}"}}"#)).collect();
            plan(&tasks.join(","))
        };
        assert_eq!(many(MAX_TASKS).problem(), None);
        assert!(many(MAX_TASKS + 1).problem().unwrap().contains("limit"));
    }
}
