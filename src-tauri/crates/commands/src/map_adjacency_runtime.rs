use super::*;

pub(super) fn map_adjacency_deployment_blocker(
    root: &Path,
    map: &domain::CanonicalMap,
) -> Result<Option<String>, CommandError> {
    let blocked: BTreeSet<_> = map.blocked_edges.iter().copied().collect();
    let extended = map.adjacency.iter().any(|(&id, row)| {
        row.iter()
            .filter(|&&other| {
                !blocked.contains(&CanonicalBlockedEdge {
                    left: id.min(other),
                    right: id.max(other),
                })
            })
            .count()
            > 16
    });
    let directed = !map.one_way_edges.is_empty();
    if !extended && !directed {
        return Ok(None);
    }
    let root = fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
            format!("无法核验邻接运行端路径：{error}"),
            true,
        )
    })?;
    let mut required: Vec<(&str, &[&str])> = vec![
        (
            "app/src/main/cpp/code/NativeAdjacency.h",
            &["#define WC2_DYNAMIC_ADJACENCY_VERSION 2"],
        ),
        (
            "app/src/main/cpp/code/NativeAdjacency.cpp",
            &[
                "ExtendedMarker = -2",
                "CScene::LoadAdjoin",
                "CScene::InitAreas",
                "CScene::NewAdjoin",
                "CScene::SaveAdjoin",
                "CScene::MakeAdjoin",
                "CScene::DelAdjoin",
                "CScene::IsAdjoin",
                "CScene::CheckAdjacent",
                "CScene::GetNumAdjacentAreas",
                "CScene::GetAdjacentAreaID",
                "CScene::GetAdjacentArea",
            ],
        ),
        (
            "app/src/main/cpp/CMakeLists.txt",
            &["code/NativeAdjacency.cpp"],
        ),
    ];
    if directed {
        required.push(("app/src/main/cpp/code/NativeAdjacency.h", &["#define WC2_DIRECTED_PASSAGE_VERSION 1"]));
        required.push(("app/src/main/cpp/code/ai/AIStrategy.cpp", &["GetIncomingAdjacentAreaIDs", "IsIncomingEnemy"]));
    }
    for (relative, tokens) in required {
        let path = root.join(relative);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Some(reason(map.map_id)))
            }
            Err(error) => {
                return Err(CommandError::new(
                    "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
                    format!("无法读取邻接运行端文件 {relative}：{error}"),
                    true,
                ))
            }
        };
        if !metadata.is_file()
            || metadata.file_type().is_symlink()
            || metadata.len() > 2 * 1024 * 1024
        {
            return Ok(Some(reason(map.map_id)));
        }
        let resolved = fs::canonicalize(&path).map_err(|error| {
            CommandError::new(
                "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
                format!("无法核验邻接运行端文件：{error}"),
                true,
            )
        })?;
        if !resolved.starts_with(&root) {
            return Ok(Some(reason(map.map_id)));
        }
        let source = fs::read_to_string(resolved).map_err(|error| {
            CommandError::new(
                "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
                format!("无法解析邻接运行端文件：{error}"),
                true,
            )
        })?;
        if !tokens.iter().all(|token| source.contains(token)) {
            return Ok(Some(reason(map.map_id)));
        }
    }
    Ok(None)
}

fn reason(map_id: u32) -> String {
    format!("地图 #{map_id} 使用扩展邻接或单向通行；目标游戏工程需要支持 ADJ2 及单向通行 AI，并重新构建 APK")
}
