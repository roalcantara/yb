//! Pure space-reconciliation planner (`SPACES_NEXT` from `config/bin/yb`).

use std::collections::HashSet;

use crate::model::{Display, Space, Window};

/// Target label range (`s<lo>`..=`s<hi>`) for one display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanEntry {
    /// 1-based yabai display index.
    pub display: u32,
    /// First slot number assigned to this display.
    pub lo: u32,
    /// Last slot number assigned to this display (inclusive).
    pub hi: u32,
}

impl PlanEntry {
    const fn want(self) -> usize {
        if self.hi < self.lo {
            0
        } else {
            (self.hi - self.lo) as usize + 1
        }
    }
}

/// Computes the display-to-slot plan: built-in first (`1..=5`), external second (`6..=10`),
/// or `1..=10` on the single display when only one screen is attached.
#[must_use]
pub fn spaces_plan(displays: &[Display], builtin: &str) -> Vec<PlanEntry> {
    let mut ordered: Vec<&Display> = displays.iter().collect();
    ordered.sort_by_key(|d| (u8::from(d.id.to_string() != builtin), d.index));
    match ordered.as_slice() {
        [] => Vec::new(),
        [only] => vec![PlanEntry {
            display: only.index,
            lo: 1,
            hi: 10,
        }],
        [first, second, ..] => vec![
            PlanEntry {
                display: first.index,
                lo: 1,
                hi: 5,
            },
            PlanEntry {
                display: second.index,
                lo: 6,
                hi: 10,
            },
        ],
    }
}

fn slot(label: &str) -> u32 {
    label
        .strip_prefix('s')
        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|rest| rest.parse::<u32>().ok())
        .unwrap_or(0)
}

fn in_range(space: &Space, entry: PlanEntry) -> bool {
    let n = slot(&space.label);
    n >= entry.lo && n <= entry.hi
}

fn on_display(entry: PlanEntry, spaces: &[Space]) -> Vec<&Space> {
    spaces.iter().filter(|sp| sp.display == entry.display).collect()
}

fn rule_cross_screen_in_range(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    let [a, b, ..] = plan else { return None };
    for (from, to) in [(*a, *b), (*b, *a)] {
        let list = on_display(from, spaces);
        if list.len() > 1
            && let Some(sp) = list.iter().find(|sp| in_range(sp, to))
        {
            return Some(vec![
                "space".to_owned(),
                sp.index.to_string(),
                "--display".to_owned(),
                to.display.to_string(),
            ]);
        }
    }
    None
}

fn rule_rebalance(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    let [a, b, ..] = plan else { return None };
    for (from, to) in [(*a, *b), (*b, *a)] {
        let list = on_display(from, spaces);
        if list.len() > from.want() && on_display(to, spaces).len() < to.want() {
            let pick = list
                .iter()
                .find(|sp| in_range(sp, to))
                .or_else(|| list.iter().find(|sp| !in_range(sp, from)))
                .or_else(|| list.last())?;
            return Some(vec![
                "space".to_owned(),
                pick.index.to_string(),
                "--display".to_owned(),
                to.display.to_string(),
            ]);
        }
    }
    None
}

fn rule_create(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    for &entry in plan {
        if on_display(entry, spaces).len() < entry.want() {
            return Some(vec![
                "space".to_owned(),
                "--create".to_owned(),
                entry.display.to_string(),
            ]);
        }
    }
    None
}

fn rule_destroy_or_empty(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    for &entry in plan {
        let list = on_display(entry, spaces);
        if list.len() <= entry.want() {
            continue;
        }
        let candidates: Vec<&Space> = list.iter().copied().filter(|sp| !in_range(sp, entry)).collect();
        let victim = candidates
            .iter()
            .copied()
            .find(|sp| sp.windows.is_empty())
            .or_else(|| candidates.first().copied())
            .or_else(|| list.last().copied())?;
        if let Some(&first_win) = victim.windows.first() {
            let keep = list
                .iter()
                .copied()
                .find(|sp| in_range(sp, entry))
                .or_else(|| list.iter().copied().find(|sp| sp.index != victim.index))?;
            return Some(vec![
                "window".to_owned(),
                first_win.to_string(),
                "--space".to_owned(),
                keep.index.to_string(),
            ]);
        }
        return Some(vec![
            "space".to_owned(),
            victim.index.to_string(),
            "--destroy".to_owned(),
        ]);
    }
    None
}

fn rule_label(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    for &entry in plan {
        let list = on_display(entry, spaces);
        let mut seen_labels: HashSet<&str> = HashSet::new();
        let mut ok_indices: HashSet<usize> = HashSet::new();
        let mut ok_slots: HashSet<u32> = HashSet::new();
        for (idx, sp) in list.iter().enumerate() {
            if in_range(sp, entry) && seen_labels.insert(sp.label.as_str()) {
                ok_indices.insert(idx);
                ok_slots.insert(slot(&sp.label));
            }
        }
        let missing = (entry.lo..=entry.hi).find(|n| !ok_slots.contains(n));
        let todo = list
            .iter()
            .enumerate()
            .find(|(idx, _)| !ok_indices.contains(idx))
            .map(|(_, sp)| *sp);
        if let (Some(slot_num), Some(target)) = (missing, todo) {
            return Some(vec![
                "space".to_owned(),
                target.index.to_string(),
                "--label".to_owned(),
                format!("s{slot_num}"),
            ]);
        }
    }
    None
}

fn rule_bubble_sort(spaces: &[Space], plan: &[PlanEntry]) -> Option<Vec<String>> {
    for &entry in plan {
        let list = on_display(entry, spaces);
        for idx in 1..list.len() {
            if slot(&list[idx - 1].label) > slot(&list[idx].label) {
                return Some(vec![
                    "space".to_owned(),
                    list[idx].index.to_string(),
                    "--move".to_owned(),
                    "prev".to_owned(),
                ]);
            }
        }
    }
    None
}

/// Computes the next single `yabai -m` message needed to converge `spaces` to `plan`, or `None` when settled.
#[must_use]
pub fn next_step(spaces: &[Space], windows: &[Window], plan: &[PlanEntry], labels_only: bool) -> Option<Vec<String>> {
    let sticky: HashSet<u64> = windows.iter().filter(|w| w.is_sticky).map(|w| w.id).collect();
    let cleaned: Vec<Space> = spaces
        .iter()
        .filter(|sp| !sp.is_native_fullscreen)
        .map(|sp| {
            let mut copy = sp.clone();
            copy.windows.retain(|wid| !sticky.contains(wid));
            copy
        })
        .collect();

    if !labels_only {
        if let Some(step) = rule_cross_screen_in_range(&cleaned, plan) {
            return Some(step);
        }
        if let Some(step) = rule_rebalance(&cleaned, plan) {
            return Some(step);
        }
        if let Some(step) = rule_create(&cleaned, plan) {
            return Some(step);
        }
        if let Some(step) = rule_destroy_or_empty(&cleaned, plan) {
            return Some(step);
        }
    }
    if let Some(step) = rule_label(&cleaned, plan) {
        return Some(step);
    }
    if !labels_only {
        return rule_bubble_sort(&cleaned, plan);
    }
    None
}
