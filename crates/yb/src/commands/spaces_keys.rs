//! `yb space`: focus a space by label (`s1`–`s10`), `next`, `prev`, or `recent`.

use crate::ctx::Ctx;

/// Focuses `target`: `next` (wrapping to `first`), `prev` (wrapping to `last`), `recent`, or `s<N>`.
#[must_use]
pub fn space(target: &str, ctx: &Ctx) -> i32 {
    let res = match target {
        "next" => {
            if ctx.yq(&["space", "--focus", "next"]).is_some() {
                Ok(Vec::new())
            } else {
                ctx.y(&["space", "--focus", "first"])
            }
        }
        "prev" => {
            if ctx.yq(&["space", "--focus", "prev"]).is_some() {
                Ok(Vec::new())
            } else {
                ctx.y(&["space", "--focus", "last"])
            }
        }
        "recent" => ctx.y(&["space", "--focus", "recent"]),
        n => {
            let label = format!("s{n}");
            ctx.y(&["space", "--focus", &label])
        }
    };
    res.err().unwrap_or(0)
}
