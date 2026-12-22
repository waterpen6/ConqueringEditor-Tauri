use super::*;

fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let target = root.join("project");
    fs::create_dir(&target).unwrap();
    let transactions = root.join("transactions");
    (temp, target, transactions)
}

#[test]
fn stale_read_baseline_rejects_commit_before_any_write() {
    let (_temp, root, transactions) = fixture();
    fs::write(root.join("code.cpp"), b"original").unwrap();
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "stale").unwrap();
    exchange.stage_file(Path::new("code.cpp"), b"upgrade").unwrap();
    exchange.expect_target_sha256(Path::new("code.cpp"), Some(&contract_bytes(b"original").sha256)).unwrap();
    fs::write(root.join("code.cpp"), b"external edit").unwrap();
    assert!(exchange.commit().is_err());
    assert_eq!(fs::read(root.join("code.cpp")).unwrap(), b"external edit");
}

#[test]
fn newly_created_user_asset_is_not_overwritten() {
    let (_temp, root, transactions) = fixture();
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "added").unwrap();
    exchange.stage_file(Path::new("image.png"), b"template default").unwrap();
    exchange.expect_target_sha256(Path::new("image.png"), None).unwrap();
    fs::write(root.join("image.png"), b"user artwork").unwrap();
    assert!(exchange.commit().is_err());
    assert_eq!(fs::read(root.join("image.png")).unwrap(), b"user artwork");
}

#[test]
fn interrupted_backup_can_recover_or_resume_with_partial_evidence() {
    for resume in [false, true] {
        let (_temp, root, transactions) = fixture();
        for name in ["a.cpp", "b.cpp"] { fs::write(root.join(name), b"original").unwrap(); }
        let mut exchange = prepare_file_batch_exchange(&root, &transactions, "backup-interrupted").unwrap();
        for name in ["a.cpp", "b.cpp", "new.h"] {
            exchange.stage_file(Path::new(name), b"updated").unwrap();
        }
        let entries = exchange.prepare_entries().unwrap();
        exchange.write_manifest("preparing", &entries).unwrap();
        exchange.cleanup_on_drop = false;
        fs::write(exchange.backup.join("a.cpp"), b"partial").unwrap();
        let backup = exchange.backup.clone();
        drop(exchange);

        let report = scan_file_batch_recovery(&root, &transactions).unwrap();
        assert!(report.entries[0].recoverable, "{report:?}");
        let hash = report.entries[0].manifest_sha256.as_deref().unwrap();
        if resume {
            resume_file_batch_exchange(&root, &transactions, "backup-interrupted", hash).unwrap();
            for name in ["a.cpp", "b.cpp", "new.h"] {
                assert_eq!(fs::read(root.join(name)).unwrap(), b"updated");
            }
            for name in ["a.cpp", "b.cpp"] { assert_eq!(fs::read(backup.join(name)).unwrap(), b"original"); }
        } else {
            let result = recover_file_batch_exchange(&root, &transactions, "backup-interrupted", hash).unwrap();
            assert_eq!(result.restored_file_count, 0);
            for name in ["a.cpp", "b.cpp"] { assert_eq!(fs::read(root.join(name)).unwrap(), b"original"); }
            assert!(!root.join("new.h").exists());
            assert_eq!(fs::read(backup.join("a.cpp")).unwrap(), b"partial");
        }
        assert!(!scan_file_batch_recovery(&root, &transactions).unwrap().requires_attention());
    }
}

#[test]
fn interrupted_backup_does_not_accept_or_overwrite_external_changes() {
    let (_temp, root, transactions) = fixture();
    fs::write(root.join("code.cpp"), b"original").unwrap();
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "backup-conflict").unwrap();
    exchange.stage_file(Path::new("code.cpp"), b"updated").unwrap();
    let entries = exchange.prepare_entries().unwrap();
    exchange.write_manifest("preparing", &entries).unwrap();
    exchange.cleanup_on_drop = false;
    drop(exchange);
    fs::write(root.join("code.cpp"), b"external").unwrap();

    let report = scan_file_batch_recovery(&root, &transactions).unwrap();
    assert!(report.requires_attention());
    assert!(!report.entries[0].recoverable);
    let hash = report.entries[0].manifest_sha256.as_deref().unwrap();
    assert!(recover_file_batch_exchange(&root, &transactions, "backup-conflict", hash).is_err());
    assert!(resume_file_batch_exchange(&root, &transactions, "backup-conflict", hash).is_err());
    assert_eq!(fs::read(root.join("code.cpp")).unwrap(), b"external");
}

#[test]
fn batched_files_commit_and_recovery_preserve_original_bytes() {
    let (_root, target, transactions) = fixture();
    let mut exchange = prepare_file_batch_exchange(&target, &transactions, "parallel-commit").unwrap();
    let files = (0..64).map(|index| (PathBuf::from(format!("images/{index}.bin")), vec![index as u8; 4096])).collect::<Vec<_>>();
    exchange.stage_files(&files).unwrap();
    assert!(exchange.stage_files(&files[..1]).is_err());
    let result = exchange.commit().unwrap();
    assert_eq!(result.applied_file_count, files.len());
    for (relative, bytes) in files { assert_eq!(fs::read(target.join(relative)).unwrap(), bytes); }
}

#[test]
fn batched_removals_keep_independent_backups_and_reject_aliases() {
    let (_temp, target, transactions) = fixture();
    let paths = (0..40).map(|index| PathBuf::from(format!("{index}.bin"))).collect::<Vec<_>>();
    for (index, path) in paths.iter().enumerate() { fs::write(target.join(path), [index as u8; 64]).unwrap(); }
    fs::write(target.join("kept.bin"), b"retained").unwrap();
    let mut exchange = prepare_file_batch_exchange(&target, &transactions, "remove-batch").unwrap();
    assert!(exchange.stage_removals(&["0.bin".into(), "0.BIN".into()]).is_err());
    assert!(exchange.stage_removals(&["0.bin".into(), "missing.bin".into()]).is_err());
    exchange.stage_removals(&paths).unwrap();
    let result = exchange.commit().unwrap();
    for (index, path) in paths.iter().enumerate() {
        assert!(!target.join(path).exists());
        fs::write(target.join(path), b"new file at the old path").unwrap();
        assert_eq!(fs::read(result.backup_path.join(path)).unwrap(), [index as u8; 64]);
    }
    assert_eq!(fs::read(target.join("kept.bin")).unwrap(), b"retained");
}

#[test]
fn parallel_failure_joins_writers_before_rolling_back() {
    let (_root, target, transactions) = fixture();
    let mut exchange = prepare_file_batch_exchange(&target, &transactions, "parallel-failure").unwrap();
    let files = (0..32).map(|index| (PathBuf::from(format!("{index:02}.bin")), vec![index as u8; 4096])).collect::<Vec<_>>();
    for (path, _) in &files { fs::write(target.join(path), b"before").unwrap(); }
    exchange.stage_files(&files).unwrap();
    let entries = exchange.prepare_entries().unwrap();
    exchange.back_up_entries(&entries).unwrap();
    exchange.write_manifest("prepared", &entries).unwrap();
    exchange.cleanup_on_drop = false;
    fs::write(exchange.staging.join(&files[1].0), b"tampered after preparation").unwrap();
    let error = run_file_batch(&entries, &|entry|
        exchange.apply_entry(entry).and_then(|_| exchange.verify_applied(entry))).unwrap_err();
    let attempted = (0..entries.len()).collect::<Vec<_>>();
    exchange.rollback_after_failure(&entries, &attempted, error);
    for (path, _) in files { assert_eq!(fs::read(target.join(path)).unwrap(), b"before"); }
}

#[cfg(windows)]
#[test]
fn moved_removals_recover_or_resume_after_partial_commit() {
    for resume in [false, true] {
        let (_temp, target, transactions) = fixture();
        for name in ["a.bin", "b.bin"] { fs::write(target.join(name), name.as_bytes()).unwrap(); }
        let mut exchange = prepare_file_batch_exchange(&target, &transactions, "move-partial").unwrap();
        exchange.stage_removals(&["a.bin".into(), "b.bin".into()]).unwrap();
        let mut entries = exchange.prepare_entries().unwrap();
        for entry in &mut entries { entry.move_backup = true; }
        exchange.write_manifest("prepared", &entries).unwrap();
        exchange.cleanup_on_drop = false;
        fs::rename(target.join("a.bin"), exchange.backup.join("a.bin")).unwrap();
        exchange.verify_applied(&entries[0]).unwrap();
        drop(entries);
        drop(exchange);
        let report = scan_file_batch_recovery(&target, &transactions).unwrap();
        assert!(report.entries[0].recoverable, "{:?}", report);
        let hash = report.entries[0].manifest_sha256.as_deref().unwrap();
        if resume { resume_file_batch_exchange(&target, &transactions, "move-partial", hash).unwrap(); }
        else { recover_file_batch_exchange(&target, &transactions, "move-partial", hash).unwrap(); }
        for name in ["a.bin", "b.bin"] {
            if resume {
                assert!(!target.join(name).exists());
                assert_eq!(fs::read(transactions.join("move-partial/backup").join(name)).unwrap(), name.as_bytes());
            } else { assert_eq!(fs::read(target.join(name)).unwrap(), name.as_bytes()); }
        }
    }
}

#[cfg(windows)]
#[test]
fn multiply_linked_removals_keep_a_separate_backup() {
    let (_temp, target, transactions) = fixture();
    fs::write(target.join("a.bin"), b"original").unwrap();
    fs::hard_link(target.join("a.bin"), target.join("alias.bin")).unwrap();
    let mut exchange = prepare_file_batch_exchange(&target, &transactions, "move-alias").unwrap();
    exchange.stage_removals(&["a.bin".into()]).unwrap();
    let result = exchange.commit().unwrap();
    fs::write(target.join("alias.bin"), b"changed").unwrap();
    assert_eq!(fs::read(result.backup_path.join("a.bin")).unwrap(), b"original");
}

#[test]
fn failed_rollback_preserves_conflicts_and_restores_other_files() {
    let (_temp, root, transactions) = fixture();
    for name in ["a.cpp", "b.cpp"] { fs::write(root.join(name), b"original").unwrap(); }
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "conflict").unwrap();
    for name in ["a.cpp", "b.cpp"] { exchange.stage_file(Path::new(name), b"upgraded").unwrap(); }
    let entries = exchange.prepare_entries().unwrap();
    exchange.back_up_entries(&entries).unwrap();
    exchange.write_manifest("prepared", &entries).unwrap();
    exchange.cleanup_on_drop = false;
    exchange.apply_entry(&entries[0]).unwrap();
    fs::write(root.join("b.cpp"), b"external edit").unwrap();
    let error = exchange.apply_entry(&entries[1]).unwrap_err();
    let failure = exchange.rollback_after_failure(&entries, &[0, 1], error);
    assert!(failure.message.contains("自动回滚失败"));
    assert_eq!(fs::read(root.join("a.cpp")).unwrap(), b"original");
    assert_eq!(fs::read(root.join("b.cpp")).unwrap(), b"external edit");
    assert_eq!(fs::read(exchange.backup.join("b.cpp")).unwrap(), b"original");
    let report = scan_file_batch_recovery(&root, &transactions).unwrap();
    assert!(report.requires_attention());
    assert!(!report.entries[0].recoverable);
}

#[test]
fn failed_new_file_write_does_not_delete_external_content() {
    let (_temp, root, transactions) = fixture();
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "new-conflict").unwrap();
    exchange.stage_file(Path::new("new.h"), b"upgrade").unwrap();
    let entries = exchange.prepare_entries().unwrap();
    fs::write(root.join("new.h"), b"external file").unwrap();
    assert!(exchange.restore_entry(&entries[0]).is_err());
    assert_eq!(fs::read(root.join("new.h")).unwrap(), b"external file");
}

#[cfg(windows)]
#[test]
fn unchanged_locked_file_does_not_prevent_other_rollbacks() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let (_temp, root, transactions) = fixture();
    for name in ["a.cpp", "b.cpp"] { fs::write(root.join(name), b"original").unwrap(); }
    let mut exchange = prepare_file_batch_exchange(&root, &transactions, "locked").unwrap();
    for name in ["a.cpp", "b.cpp"] { exchange.stage_file(Path::new(name), b"upgrade").unwrap(); }
    let entries = exchange.prepare_entries().unwrap();
    exchange.back_up_entries(&entries).unwrap();
    exchange.apply_entry(&entries[0]).unwrap();
    let _locked = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(root.join("b.cpp")).unwrap();
    let error = exchange.apply_entry(&entries[1]).unwrap_err();
    let failure = exchange.rollback_after_failure(&entries, &[0, 1], error);
    assert!(failure.message.contains("已从独立备份逆序回滚"));
    assert_eq!(fs::read(root.join("a.cpp")).unwrap(), b"original");
    assert_eq!(fs::read(root.join("b.cpp")).unwrap(), b"original");
}
