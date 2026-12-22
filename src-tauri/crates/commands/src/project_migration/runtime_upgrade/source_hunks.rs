use super::source_catalog::Hunk;

struct Edit { start: usize, end: usize, after: String }



pub(super) fn compose(base: &str, steps: &[Hunk], target: &str) -> Option<Vec<Hunk>> {
    let mut text = base.to_owned();
    let mut edits = Vec::<Edit>::new();
    for step in steps {
        if text.matches(&step.before).count() != 1 { return None; }
        let start = text.find(&step.before)?;
        let end = start + step.before.len();
        let (base_start, expanded_start) = boundary(&edits, start, false);
        let (base_end, expanded_end) = boundary(&edits, end, true);
        let after = format!("{}{}{}", &text[expanded_start..start], step.after, &text[end..expanded_end]);
        edits.retain(|edit| edit.end <= base_start || edit.start >= base_end);
        edits.push(Edit { start: base_start, end: base_end, after });
        edits.sort_by_key(|edit| edit.start);
        text.replace_range(start..end, &step.after);
    }
    if text != target { return None; }
    let mut result = Vec::new();
    for edit in edits {
        let before = base.get(edit.start..edit.end)?;
        if before == edit.after { continue; }
        if before.is_empty() || edit.after.is_empty() || base.matches(before).count() != 1
            || target.matches(&edit.after).count() != 1 { return None; }
        result.push(Hunk { before: before.to_owned(), after: edit.after });
    }
    if result.is_empty() || result.len() > 64 { return None; }
    let mut forward = base.to_owned();
    for hunk in &result {
        if forward.matches(&hunk.before).count() != 1 { return None; }
        forward = forward.replacen(&hunk.before, &hunk.after, 1);
    }
    let mut reverse = target.to_owned();
    for hunk in result.iter().rev() {
        if reverse.matches(&hunk.after).count() != 1 { return None; }
        reverse = reverse.replacen(&hunk.after, &hunk.before, 1);
    }
    (forward == target && reverse == base).then_some(result)
}



fn boundary(edits: &[Edit], position: usize, right: bool) -> (usize, usize) {
    let (mut source, mut rendered) = (0, 0);
    for edit in edits {
        let start = rendered + edit.start - source;
        if position <= start { return (source + position - rendered, position); }
        let end = start + edit.after.len();
        if position < end {
            return if right { (edit.end, end) } else { (edit.start, start) };
        }
        source = edit.end;
        rendered = end;
    }
    (source + position - rendered, position)
}
