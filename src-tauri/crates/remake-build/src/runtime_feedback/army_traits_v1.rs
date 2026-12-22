use std::{fs, path::Path};

use domain::CommandError;
use quick_xml::{events::Event, Reader};

use super::{canonical_project_file, current_patch_present, io_error, SourcePatch};

include!("army_traits_v1/patches.rs");



pub(super) fn template_source_present(path: &str, source: &str) -> bool {
    use sha2::{Digest, Sha256};
    let expected = match path {
        "app/src/main/cpp/CMakeLists.txt" => "8d4301f056ea4d2d42df8fd51434b013606950232df8a638d098a0f75d79a1e7",
        "app/src/main/cpp/code/AreaMovementCost.h" => "7e304389a1330410f3a3c2a59c04fd5ca51dc06ee2ba34e232909fecce6efb4f",
        "app/src/main/cpp/code/ArmyTraits.cpp" => "a6dae8983c750240c0925a1205e0f543b665f63ff1aedbf82c2b8dcc22d8ece7",
        "app/src/main/cpp/code/ArmyTraits.h" => "b18c22950bcbdff90e9aa1f9e78c66dca205b4f704657a41ca89fe9922ce8597",
        "app/src/main/cpp/code/CGameRes.cpp" => "3941c93fb5540258f9c53707a773d8ca9725ce3b0c77536716dc16c1f7fa5b57",
        "app/src/main/cpp/code/LlmObservation.cpp" => "1a164ec086943334f0f75a38741473b355feb08227a0f9228bc68be924b13242",
        "app/src/main/cpp/code/MapExtension.cpp" => "f4e51c315c1200568f4b4e0f0cf854c87cbfdc373e3b59920af313f55ea71d52",
        "app/src/main/cpp/code/ai/AIStrategy.cpp" => "0155870bc4fb4af39757c198a010f708e85c1a5fabb0921b3ef6b6743aeb3b9c",
        "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp" => "387e1f48d9f0361df22c4d76d094b14ea1d8e49e3cbbce76e020b0da6636ee0e",
        "app/src/main/cpp/code/ai/CActionAssistTools.cpp" => "d1240261230bf50e23bd1477a0853be4c68830bd9e7ce715bd135e242f7cadac",
        "app/src/main/cpp/code/ai/CActionAssistUnits.cpp" => "baaa29b32ed09a091a83d5d92f15cc5c81f36f3bf34656eddd321ffb06410bde",
        "app/src/main/cpp/code/basicElements/AreaArmy.cpp" => "d0abb7240032c2a5d6cbd03048de9bc3e90d030fc912e066d70d9e7dc5433d8c",
        "app/src/main/cpp/code/basicElements/ArmyDefs.cpp" => "b6462df772ff4ca4b8e0a62e7223f306b39a5cc9d292e1d6b7307e4e331031fe",
        "app/src/main/cpp/code/basicElements/CArmy.cpp" => "81a42efa989f8acb185e8aa94d4decef0a9859a695346d7d2b799ceadbe0047d",
        "app/src/main/cpp/code/fights/FightAssist.cpp" => "c56b68c05037fc4be34809800bc501d5c28874e9f4e02353c8b6b0990675ab55",
        "app/src/main/cpp/code/fights/FightLogics.cpp" => "8d84344a34f31bd76a53e6efb8ad7de00e84e23fe1f4896df8eae37a63a51735",
        "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp" => "0e377c99c25d13c92a2a6239aef5a08f068b08a46f49be714097063e22ca6d3c",
        "app/src/main/cpp/code/guiInteraction/CScene.cpp" => "6bbd045254beec0c544930b2798d2c6c2855690093a07d2d614d7e51b95e5448",
        "app/src/main/cpp/code/scenario_events/Validation.cpp" => "4fc481fc8ae46ec7cbf484b2ccc29e88855aa74fa6925cfad54ac4d4792b6281",
        "app/src/main/cpp/code/scenario_events/World.cpp" => "a80a6864a103f07f62e1f36cd4896549729c3df6b4f27b1fb30c1a723b60985a",
        "app/src/main/cpp/easytech/includes/easytech/ArmyDef.h" => "d836a283140f8ccf774ba34631c6b5f8f511b340d6b62d0d8547984c4dccf4fa",
        _ => return false,
    };
    format!("{:x}", Sha256::digest(source.as_bytes())) == expected
}

pub(super) fn is_addition(path: &str) -> bool {
    matches!(path, "app/src/main/cpp/code/ArmyTraits.h" | "app/src/main/cpp/code/ArmyTraits.cpp")
}

pub(super) fn is_optional(path: &str) -> bool {
    path == "app/src/main/cpp/code/LlmObservation.cpp"
}

pub(super) fn has_conflicting_extension(patch: &SourcePatch, source: &str) -> bool {
    let symbols = [
        "bool sailor", "float sailorWaterAttackBonus", "bool mobileRetreat", "bool crossCountry",
        "int GetArmyTransitionMovementCost(",
        "int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army)",
    ];
    symbols.iter().any(|symbol| patch.after.contains(symbol)
        && !patch.before.iter().any(|before| before.contains(symbol))
        && source.contains(symbol))
}

pub(super) fn verify_required(root: &Path, assets: &Path) -> Result<(), CommandError> {
    if !assets.join("armydef.xml").try_exists().map_err(io_error)? { return Ok(()); }
    let path = canonical_project_file(assets, "armydef.xml", "兵种特性定义")?;
    if fs::metadata(&path).map_err(io_error)?.len() > 16 * 1024 * 1024 {
        return Err(io_error("兵种特性定义超过 16 MiB"));
    }
    let bytes = fs::read(path).map_err(io_error)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    let mut required = false;
    loop {
        match reader.read_event().map_err(io_error)? {
            Event::Start(element) | Event::Empty(element) if element.name().as_ref() == b"army" => {
                for attribute in element.attributes().with_checks(true) {
                    let attribute = attribute.map_err(io_error)?;
                    if !matches!(attribute.key.as_ref(), b"sailor" | b"mobileretreat" | b"crosscountry") { continue; }
                    let value = attribute.decoded_and_normalized_value(
                        quick_xml::XmlVersion::Implicit1_0, reader.decoder()).map_err(io_error)?;
                    let enabled = value.parse::<i32>().map_err(io_error)?;
                    if !(0..=1).contains(&enabled) { return Err(io_error("兵种特性开关只能为 0 或 1")); }
                    required |= enabled == 1;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !required { return Ok(()); }
    let mut sources = std::collections::BTreeMap::new();
    for patch in PATCHES {
        if is_optional(patch.path) { continue; }
        if !sources.contains_key(patch.path) {
            let path = canonical_project_file(root, patch.path, "兵种特性运行源码")
                .map_err(|_| unsupported(patch.path))?;
            let source = fs::read_to_string(path).map_err(io_error)?.replace("\r\n", "\n");
            let known = template_source_present(patch.path, &source);
            sources.insert(patch.path, (source, known));
        }
        let (source, known) = &sources[patch.path];
        if !*known && !current_patch_present(patch, source) { return Err(unsupported(patch.path)); }
    }
    Ok(())
}

fn unsupported(path: &str) -> CommandError {
    CommandError::new("ARMY_TRAITS_RUNTIME_UPGRADE_REQUIRED",
        format!("工程已启用水兵、机动或越野特性，但相关游戏源码使用不同实现（{path}）。请通过新版模板升级游戏逻辑；自定义源码、兵种配置与草稿均已保留。"), false)
}

