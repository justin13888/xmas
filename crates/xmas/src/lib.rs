//! The piece registry, shared by the CLI and `xtask`.

pub mod live;

use engine::entry;
use engine::piece::Entry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Shown in `xmas list`, recorded by `record-all`.
    Promoted,
    /// Under evaluation (before selection).
    Candidate,
    /// Lost the selection; still runnable by id.
    Archived,
    /// Tooling only (test card).
    Hidden,
}

#[derive(Clone, Copy)]
pub struct Registered {
    pub entry: Entry,
    pub status: Status,
}

macro_rules! reg {
    ($ty:ty, $id:literal, $ver:literal, $status:expr) => {
        Registered {
            entry: entry!($ty, $id, $ver),
            status: $status,
        }
    };
}

/// Every piece variant. Order = display order. The last version of a name is its default.
pub fn registry() -> Vec<Registered> {
    use Status::*;
    vec![
        reg!(engine::testcard::TestCard, "testcard@v1", "v1", Hidden),
        // Promoted, in rank order (see docs/decisions.md).
        reg!(snowflake::v1::Snowflake, "snowflake@v1", "v1", Promoted),
        reg!(aurora::v1::Aurora, "aurora@v1", "v1", Archived),
        reg!(aurora::v2::Aurora, "aurora@v2", "v2", Promoted),
        reg!(fireplace::v1::Fireplace, "fireplace@v1", "v1", Promoted),
        reg!(snowtree::v1::SnowTree, "snowtree@v1", "v1", Promoted),
        // Archived attempts: still runnable by name.
        reg!(village::v1::Village, "village@v1", "v1", Archived),
        reg!(globe::v1::Globe, "globe@v1", "v1", Archived),
    ]
}

/// Resolve `name` (latest version) or `name@vN` (exact).
pub fn resolve(id: &str) -> Option<Entry> {
    let reg = registry();
    if id.contains('@') {
        return reg.iter().find(|r| r.entry.id == id).map(|r| r.entry);
    }
    reg.iter()
        .rev()
        .find(|r| r.entry.meta.name == id)
        .map(|r| r.entry)
}

/// Latest version of every piece name with the given status, in display order.
pub fn latest_with(status: Status) -> Vec<Entry> {
    let reg = registry();
    let mut names: Vec<&str> = Vec::new();
    for r in &reg {
        if !names.contains(&r.entry.meta.name) {
            names.push(r.entry.meta.name);
        }
    }
    names
        .into_iter()
        .filter_map(|n| {
            let latest = reg.iter().rev().find(|r| r.entry.meta.name == n)?;
            (latest.status == status).then_some(latest.entry)
        })
        .collect()
}

/// All versions of a piece name, oldest first.
pub fn versions(name: &str) -> Vec<Entry> {
    registry()
        .into_iter()
        .filter(|r| r.entry.meta.name == name)
        .map(|r| r.entry)
        .collect()
}
