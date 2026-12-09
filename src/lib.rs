//! The Capacity Report (ADR-0072, amendments 2026-11-12 and 2026-12-09):
//! the size of what the node's own Xmip Storage keeps and how fast it
//! grows, the room left beside it, and each queue's depth.
//!
//! Data that already exists, read by section 25 itself
//! ([`report::catalog::Data::Read`]): what the running node publishes of
//! itself now ([`report::quest::Installation::publication`]), read by
//! [`report::published`]. A row for its Storage, where it keeps Xmip
//! Storage's files — `stored_bytes`, `growth_bytes_per_hour` and
//! `room_bytes` at `<node>/storage` — then a row per Send Port's queue,
//! what waits in it as Xmip Storage counts it: for a retry's due time
//! (`retrying`) and, failed, for an operator; then a row per Work Process
//! whose queue holds Messages that failed. Its state is the mood the node
//! says of each. It reads and changes nothing.

use node::Stage;
use node::artifact::{self, ArtifactKind};
use observe::{Counted, FailedMessages, Health, Publication, WorkProcessInstances, grouped};
use serde_json::Value;

use report::catalog::Probe;
use report::published::{MOODS, Scope, scopes};
use report::quest::Installation;
use report::sheet::{Line, Sheet};

/// The Report's name, as it is listed and opened by.
pub const NAME: &str = "Capacity";

/// What it covers, in a sentence.
pub const COVERS: &str = "Each Storage node's size and how fast it grows, the room left beside \
     it, and each queue's depth.";

/// What one row is called.
pub const ROW: &str = "store or queue";

/// What a row's detail is called: what it holds.
pub const DETAIL: &str = "holds";

/// The last segment of the scope a node publishes its Storage's figures
/// at: `<node>/storage`.
const STORAGE: &str = "storage";

/// Its levels, the first first.
const LEVELS: [&str; 3] = [
    "the node, with a tally of its Storage and its queues by the mood it says of each",
    "a row for its Storage — its size, how fast it grows and the room left — then a row per \
     Send Port's queue and per Work Process's, and what waits in each",
    "one of them: each figure the node published of it, and what the node says of it",
];

/// The Capacity Report, as section 25 reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct CapacityReport;

impl Probe for CapacityReport {
    fn parameter(&self) -> Option<(&str, Vec<&str>)> {
        None
    }

    fn row(&self) -> &str {
        ROW
    }

    fn levels(&self) -> &[&str] {
        &LEVELS
    }

    fn open(
        &self,
        installation: &dyn Installation,
        _: Option<&str>,
        row: Option<&str>,
    ) -> Result<Value, String> {
        let node = &installation.configuration().service.node_name;
        sheet(node, &installation.publication()?).answered(row)
    }
}

/// What `publication`, the one node `node` publishes now, says it holds.
#[must_use]
pub fn sheet(node: &str, publication: &Publication) -> Sheet {
    let scoped = scopes(publication);
    let stores = scoped.iter().filter_map(stored);
    let queues = scoped
        .iter()
        .filter_map(|scope| queued(scope, &publication.failed_messages));
    let processes = publication
        .work_process_instances
        .iter()
        .filter(|instances| instances.failed_count > 0)
        .map(|instances| failed(publication, instances));
    Sheet {
        title: format!("What node {node} holds now, as it measured it"),
        row: ROW,
        detail: DETAIL,
        states: &MOODS,
        lines: stores.chain(queues).chain(processes).collect(),
    }
}

/// The row of a Storage, where `scope` is one and the node measured it.
fn stored(scope: &Scope<'_>) -> Option<Line> {
    if scope.beneath.rsplit('/').next() != Some(STORAGE) {
        return None;
    }
    let (kept, room) = (scope.of(Counted::Stored), scope.of(Counted::Room));
    if kept.is_none() && room.is_none() {
        return None;
    }
    let mut detail = Vec::new();
    let mut says = Vec::new();
    if let Some(kept) = kept {
        detail.push(format!("{} bytes kept", grouped(kept)));
        let growth = scope
            .of(Counted::Growth)
            .map_or_else(String::new, |growth| {
                format!(
                    ", growing {} bytes an hour since the node started",
                    grouped(growth)
                )
            });
        says.push(format!(
            "The node's own Xmip Storage keeps {} bytes in its files{growth}.",
            grouped(kept)
        ));
    }
    if let Some(room) = room {
        detail.push(format!("{} bytes of room left", grouped(room)));
        says.push(format!(
            "{} bytes of room are left where it keeps them.",
            grouped(room)
        ));
    }
    Some(Line {
        name: scope.beneath.to_string(),
        detail: detail.join(", "),
        state: scope.state(),
        says: scope.told(says.join(" ")),
        behind: scope.behind(),
        actions: Vec::new(),
    })
}

/// The row of a Send Port's queue, where `scope` is a Send Port: what
/// waits in it for a retry, from its figures, and failed for an operator,
/// from `failed`, what the node publishes of each Port's failed Messages.
fn queued(scope: &Scope<'_>, failed: &[FailedMessages]) -> Option<Line> {
    let (Stage::Send, name) = scope.staged()? else {
        return None;
    };
    let retrying = scope.of(Counted::Retrying)?;
    let held = failed.iter().find(|port| {
        artifact::beneath(&port.node, ArtifactKind::SendPort, &port.send_port) == scope.scope
    });
    let failing = held.map_or(0, |port| port.count);
    let waiting = retrying.saturating_add(failing);
    let mut says = format!(
        "The queue of the Send Port {name} holds {} Messages that wait: {} for a retry's due \
         time, and {} that failed, for an operator's Retry or Dismiss.",
        grouped(waiting),
        grouped(retrying),
        grouped(failing)
    );
    if held.is_some_and(|port| port.blocked) {
        says.push_str(" One of those that failed blocks its sequence until an operator acts.");
    }
    Some(Line {
        name: scope.beneath.to_string(),
        detail: format!(
            "{} waiting: {} for a retry, {} for an operator",
            grouped(waiting),
            grouped(retrying),
            grouped(failing)
        ),
        state: scope.state(),
        says: scope.told(says),
        behind: scope.behind(),
        actions: Vec::new(),
    })
}

/// The row of a Work Process whose queue holds Messages that failed.
fn failed(publication: &Publication, instances: &WorkProcessInstances) -> Line {
    let scope = artifact::beneath(
        &instances.node,
        ArtifactKind::WorkProcess,
        &instances.work_process,
    );
    let said = publication
        .records
        .iter()
        .find(|record| record.scope == scope)
        .map_or(Health::Fine, |record| record.health);
    let failing = grouped(instances.failed_count);
    Line {
        name: format!("Work Process {}", instances.work_process),
        detail: format!("{failing} failed, for an operator"),
        state: said.word(),
        says: format!(
            "The queue of the Work Process {} holds {failing} Messages that failed, waiting for \
             an operator's Retry or Dismiss.",
            instances.work_process
        ),
        behind: Vec::new(),
        actions: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
