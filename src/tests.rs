use observe::WorkProcessInstances;
use observe::{Count, Counted, FailedMessages, Health, HealthRecord, Publication};
use serde_json::Value;

use super::*;
use report::fixture::Composed;

/// The test cluster's first node, as its scope is written.
fn node() -> String {
    configure::fixture::test_cluster().node_scope(0)
}

fn count(beneath: &str, counted: Counted, value: u64) -> Count {
    Count {
        scope: format!("{}/{beneath}", node()),
        counted,
        value,
        window_start_unix_nanos: 7,
        window_end_unix_nanos: 7,
        observed_unix_nanos: 7,
    }
}

/// Node `d` keeping 1,500,000 bytes, grown 2,000 an hour, 9,000,000 left;
/// its Send Port `out` with 3 waiting for a retry and 2 failed, one of
/// them blocking; `quiet` with none; the Work Process `invoices` with 4
/// failed and `clean` with none.
fn published() -> Publication {
    Publication {
        node: node(),
        records: vec![HealthRecord {
            scope: format!("{}/SendPort/out", node()),
            health: Health::Done,
            severity: 50,
            evidence: "2 failed waiting for an operator".to_string(),
            observed_unix_nanos: 7,
        }],
        counts: vec![
            count("storage", Counted::Stored, 1_500_000),
            count("storage", Counted::Growth, 2_000),
            count("storage", Counted::Room, 9_000_000),
            count("storage", Counted::Sync, 40),
            count("SendPort/out", Counted::Messages, 10),
            count("SendPort/out", Counted::Retrying, 3),
            count("SendPort/quiet", Counted::Retrying, 0),
            count("ReceiveLocation/in", Counted::Streams, 12),
        ],
        failed_messages: vec![FailedMessages {
            node: node(),
            send_port: "out".to_string(),
            count: 2,
            blocked: true,
            ..FailedMessages::default()
        }],
        work_process_instances: vec![
            WorkProcessInstances {
                node: node(),
                work_process: "invoices".to_string(),
                failed_count: 4,
                ..WorkProcessInstances::default()
            },
            WorkProcessInstances {
                node: node(),
                work_process: "clean".to_string(),
                ..WorkProcessInstances::default()
            },
        ],
        ..Publication::default()
    }
}

fn opened(row: Option<&str>) -> Value {
    let installation = Composed::of("").publishing(published());
    CapacityReport
        .open(&installation, None, row)
        .expect("opened")
}

#[test]
fn the_storage_then_each_queue_with_what_it_holds_and_the_mood_said() {
    let answer = opened(None);
    let rows: Vec<(&str, &str, &str)> = answer["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            (
                row["name"].as_str().expect("named"),
                row["detail"].as_str().expect("detailed"),
                row["state"].as_str().expect("stated"),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                "storage",
                "1,500,000 bytes kept, 9,000,000 bytes of room left",
                "fine"
            ),
            (
                "SendPort/out",
                "5 waiting: 3 for a retry, 2 for an operator",
                "done"
            ),
            (
                "SendPort/quiet",
                "0 waiting: 0 for a retry, 0 for an operator",
                "fine"
            ),
            ("Work Process invoices", "4 failed, for an operator", "fine"),
        ]
    );
}

#[test]
fn the_storage_in_full_says_how_fast_it_grows_and_a_queue_what_blocks() {
    let storage = &opened(Some("storage"))["full"];
    assert_eq!(
        storage["says"],
        "The node's own Xmip Storage keeps 1,500,000 bytes in its files, growing 2,000 bytes \
         an hour since the node started. 9,000,000 bytes of room are left where it keeps them."
    );
    let behind = storage["behind"].as_array().expect("behind");
    assert!(
        behind
            .iter()
            .any(|one| one["counted"] == "growth_bytes_per_hour" && one["value"] == 2_000)
    );
    let out = opened(Some("SendPort/out"))["full"]["says"].clone();
    assert!(
        out.as_str().is_some_and(|says| says
            .contains("One of those that failed blocks its sequence until an operator acts.")),
        "{out}"
    );
}
