use super::*;





pub fn merge_known_runtime_source(path: &str, original: &str, target: &str) -> Option<Vec<u8>> {
    let expected = target.replace("\r\n", "\n");
    let mut source = original.to_owned();
    if source.replace("\r\n", "\n") == expected { return Some(source.into_bytes()); }
    let patches: Vec<_> = compatibility_groups().into_iter().flat_map(|(_, patches)| patches)
        .filter(|patch| patch.path == path).collect();
    for (index, patch) in patches.iter().enumerate() {
        let normalized = source.replace("\r\n", "\n");
        let mut candidates = BTreeMap::new();
        for before in patch.before {
            let (mut before, mut after) = ((*before).to_owned(), patch.after.to_owned());
            collect_candidate(&normalized, &expected, &before, &after, &mut candidates);
            for successor in &patches[index + 1..] {
                evolve(&mut before, successor);
                evolve(&mut after, successor);
                collect_candidate(&normalized, &expected, &before, &after, &mut candidates);
            }
        }
        if candidates.len() != 1 { continue; }
        let (_, (before, after)) = candidates.into_iter().next()?;
        let start = normalized.find(&before)?;
        let begin = original_offset(&source, start);
        let end = original_offset(&source, start + before.len());
        let newline = if source[begin..end].contains("\r\n") { "\r\n" } else { "\n" };
        source.replace_range(begin..end, &after.replace('\n', newline));
        if source.replace("\r\n", "\n") == expected { return Some(source.into_bytes()); }
    }
    None
}

fn evolve(fragment: &mut String, successor: &SourcePatch) {
    if fragment.contains(successor.after) { return; }
    let matches: Vec<_> = successor.before.iter().filter(|before| fragment.matches(**before).count() == 1).collect();
    if matches.len() == 1 { *fragment = fragment.replacen(*matches[0], successor.after, 1); }
}

fn collect_candidate(source: &str, target: &str, before: &str, after: &str,
    candidates: &mut BTreeMap<String, (String, String)>) {
    if before == after || before.is_empty() || after.is_empty() || source.matches(before).count() != 1
        || target.matches(after).count() != 1 { return; }
    let existing = source.matches(after).count();
    if existing != 0 && (!before.contains(after) || source.replacen(before, "", 1).contains(after)) { return; }
    let next = source.replacen(before, after, 1);
    if next.matches(after).count() != 1 || next.replacen(after, before, 1) != source { return; }
    
    candidates.entry(next).or_insert_with(|| (before.to_owned(), after.to_owned()));
}

fn original_offset(source: &str, normalized: usize) -> usize {
    let bytes = source.as_bytes();
    let mut position = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if position == normalized { return index; }
        if *byte != b'\r' || bytes.get(index + 1) != Some(&b'\n') { position += 1; }
    }
    bytes.len()
}
