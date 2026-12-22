use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MainHudElementId {
    Round,
    Card,
    Pause,
    Resources,
    TileInfo,
    ArmySelector,
    RoundPopupBoard,
    RoundPopupRoundText,
    RoundPopupMoneyText,
    RoundPopupIndustryText,
    RoundPopupMedals,
    RoundPopupBank,
    RoundPopupConfirm,
    PausePopupBoard,
    PausePopupResume,
    PausePopupSave,
    PausePopupOptions,
    PausePopupRestart,
    PausePopupQuit,
    SaveScreenBackground,
    SaveScreenAutoSlot,
    SaveScreenLeftTop,
    SaveScreenLeftMiddle,
    SaveScreenLeftBottom,
    SaveScreenRightTop,
    SaveScreenRightMiddle,
    SaveScreenRightBottom,
    SaveScreenBack,
    SaveScreenConfirm,
    OptionsScreenBackground,
    OptionsScreenBoard,
    OptionsScreenMusic,
    OptionsScreenEffects,
    OptionsScreenAnimation,
    OptionsScreenHighDefinition,
    OptionsScreenSpeed,
    OptionsScreenBack,
    OptionsScreenConfirm,
    CommanderScreenBackground,
    CommanderScreenPortrait,
    CommanderScreenInfoBoard,
    CommanderScreenWoodenBox,
    CommanderScreenIntroBoard,
    CommanderScreenRankMedal,
    CommanderScreenWarMedals,
    CommanderScreenMedalCounter,
    CommanderScreenUpgrade,
    CommanderScreenBack,
    CountrySelectMap,
    CountrySelectFlags,
    CountrySelectIntroBoard,
    CountrySelectList,
    CountrySelectMedalCounter,
    CountrySelectBack,
    CountrySelectConfirm,
    CountrySelectNewBackground,
    CountrySelectNewFlagStrip,
    CountrySelectNewPortrait,
    CountrySelectNewDescriptionBoard,
    
    CountrySelectNewDescriptionImage,
    CountrySelectNewTitleText,
    CountrySelectNewDescriptionText,
    VictoryResultBackground,
    VictoryResultBoard,
    VictoryResultCommander,
    VictoryResultRankStars,
    VictoryResultMedal,
    VictoryResultBack,
    VictoryResultNext,
    VictoryResultRestart,
    BattleIntroBoard,
    BattleIntroConfirm,
    BattleIntroTitle,
    BattleIntroAge,
    BattleIntroDescription,
    BattleIntroVictory,
    BattleIntroGreatVictory,
    CountrySelectVictoryText,
    LoadingScreenBackground,
    LoadingScreenTitleDefault,
    LoadingScreenTitleCn,
    LoadingScreenIndicatorDefault,
    LoadingScreenIndicatorCn,
    LoadingScreenTip,
    BankScreenBackground,
    BankScreenTitle,
    BankScreenMoney20,
    BankScreenMoney100,
    BankScreenIndustrial10,
    BankScreenIndustrial50,
    BankScreenAssetCounter,
    BankScreenMedalCounter,
    BankScreenMedalAdd,
    BankScreenTip,
    BankScreenBack,
    FloatingOverlayAutoPlayButton,
    FloatingOverlayDiplomacyButton,
    FloatingOverlayWarEventButton,
    FloatingOverlaySituationButton,
    FloatingOverlaySituationBackground,
    FloatingOverlayAutoPlayBackground,
    FloatingOverlayDiplomacyBackground,
    FloatingOverlayWarEventBackground,
    FloatingOverlayAutoPlayCloseButton,
    FloatingOverlayDiplomacyCloseButton,
    FloatingOverlayWarEventCloseButton,
    FloatingOverlaySituationCloseButton,
    FloatingOverlayLlmJournalButton,
    FloatingOverlayLlmJournalBackground,
    FloatingOverlayLlmJournalCloseButton,
    FloatingOverlayCommandStatus,
    FloatingOverlayAutoPlayStatusBar,
}

impl MainHudElementId {
    pub const ALL: [Self; 112] = [
        Self::Round,
        Self::Card,
        Self::Pause,
        Self::Resources,
        Self::TileInfo,
        Self::ArmySelector,
        Self::RoundPopupBoard,
        Self::RoundPopupRoundText,
        Self::RoundPopupMoneyText,
        Self::RoundPopupIndustryText,
        Self::RoundPopupMedals,
        Self::RoundPopupBank,
        Self::RoundPopupConfirm,
        Self::PausePopupBoard,
        Self::PausePopupResume,
        Self::PausePopupSave,
        Self::PausePopupOptions,
        Self::PausePopupRestart,
        Self::PausePopupQuit,
        Self::SaveScreenBackground,
        Self::SaveScreenAutoSlot,
        Self::SaveScreenLeftTop,
        Self::SaveScreenLeftMiddle,
        Self::SaveScreenLeftBottom,
        Self::SaveScreenRightTop,
        Self::SaveScreenRightMiddle,
        Self::SaveScreenRightBottom,
        Self::SaveScreenBack,
        Self::SaveScreenConfirm,
        Self::OptionsScreenBackground,
        Self::OptionsScreenBoard,
        Self::OptionsScreenMusic,
        Self::OptionsScreenEffects,
        Self::OptionsScreenAnimation,
        Self::OptionsScreenHighDefinition,
        Self::OptionsScreenSpeed,
        Self::OptionsScreenBack,
        Self::OptionsScreenConfirm,
        Self::CommanderScreenBackground,
        Self::CommanderScreenPortrait,
        Self::CommanderScreenInfoBoard,
        Self::CommanderScreenWoodenBox,
        Self::CommanderScreenIntroBoard,
        Self::CommanderScreenRankMedal,
        Self::CommanderScreenWarMedals,
        Self::CommanderScreenMedalCounter,
        Self::CommanderScreenUpgrade,
        Self::CommanderScreenBack,
        Self::CountrySelectMap,
        Self::CountrySelectFlags,
        Self::CountrySelectIntroBoard,
        Self::CountrySelectList,
        Self::CountrySelectMedalCounter,
        Self::CountrySelectBack,
        Self::CountrySelectConfirm,
        Self::CountrySelectNewBackground,
        Self::CountrySelectNewFlagStrip,
        Self::CountrySelectNewPortrait,
        Self::CountrySelectNewDescriptionBoard,
        Self::CountrySelectNewDescriptionImage,
        Self::CountrySelectNewTitleText,
        Self::CountrySelectNewDescriptionText,
        Self::VictoryResultBackground,
        Self::VictoryResultBoard,
        Self::VictoryResultCommander,
        Self::VictoryResultRankStars,
        Self::VictoryResultMedal,
        Self::VictoryResultBack,
        Self::VictoryResultNext,
        Self::VictoryResultRestart,
        Self::BattleIntroBoard,
        Self::BattleIntroConfirm,
        Self::BattleIntroTitle,
        Self::BattleIntroAge,
        Self::BattleIntroDescription,
        Self::BattleIntroVictory,
        Self::BattleIntroGreatVictory,
        Self::CountrySelectVictoryText,
        Self::LoadingScreenBackground,
        Self::LoadingScreenTitleDefault,
        Self::LoadingScreenTitleCn,
        Self::LoadingScreenIndicatorDefault,
        Self::LoadingScreenIndicatorCn,
        Self::LoadingScreenTip,
        Self::BankScreenBackground,
        Self::BankScreenTitle,
        Self::BankScreenMoney20,
        Self::BankScreenMoney100,
        Self::BankScreenIndustrial10,
        Self::BankScreenIndustrial50,
        Self::BankScreenAssetCounter,
        Self::BankScreenMedalCounter,
        Self::BankScreenMedalAdd,
        Self::BankScreenTip,
        Self::BankScreenBack,
        Self::FloatingOverlayAutoPlayButton,
        Self::FloatingOverlayDiplomacyButton,
        Self::FloatingOverlayWarEventButton,
        Self::FloatingOverlaySituationButton,
        Self::FloatingOverlaySituationBackground,
        Self::FloatingOverlayAutoPlayBackground,
        Self::FloatingOverlayDiplomacyBackground,
        Self::FloatingOverlayWarEventBackground,
        Self::FloatingOverlayAutoPlayCloseButton,
        Self::FloatingOverlayDiplomacyCloseButton,
        Self::FloatingOverlayWarEventCloseButton,
        Self::FloatingOverlaySituationCloseButton,
        Self::FloatingOverlayLlmJournalButton,
        Self::FloatingOverlayLlmJournalBackground,
        Self::FloatingOverlayLlmJournalCloseButton,
        Self::FloatingOverlayCommandStatus,
        Self::FloatingOverlayAutoPlayStatusBar,
    ];

    pub fn protocol_name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Card => "card",
            Self::Pause => "pause",
            Self::Resources => "resources",
            Self::TileInfo => "tileInfo",
            Self::ArmySelector => "armySelector",
            Self::RoundPopupBoard => "roundPopupBoard",
            Self::RoundPopupRoundText => "roundPopupRoundText",
            Self::RoundPopupMoneyText => "roundPopupMoneyText",
            Self::RoundPopupIndustryText => "roundPopupIndustryText",
            Self::RoundPopupMedals => "roundPopupMedals",
            Self::RoundPopupBank => "roundPopupBank",
            Self::RoundPopupConfirm => "roundPopupConfirm",
            Self::PausePopupBoard => "pausePopupBoard",
            Self::PausePopupResume => "pausePopupResume",
            Self::PausePopupSave => "pausePopupSave",
            Self::PausePopupOptions => "pausePopupOptions",
            Self::PausePopupRestart => "pausePopupRestart",
            Self::PausePopupQuit => "pausePopupQuit",
            Self::SaveScreenBackground => "saveScreenBackground",
            Self::SaveScreenAutoSlot => "saveScreenAutoSlot",
            Self::SaveScreenLeftTop => "saveScreenLeftTop",
            Self::SaveScreenLeftMiddle => "saveScreenLeftMiddle",
            Self::SaveScreenLeftBottom => "saveScreenLeftBottom",
            Self::SaveScreenRightTop => "saveScreenRightTop",
            Self::SaveScreenRightMiddle => "saveScreenRightMiddle",
            Self::SaveScreenRightBottom => "saveScreenRightBottom",
            Self::SaveScreenBack => "saveScreenBack",
            Self::SaveScreenConfirm => "saveScreenConfirm",
            Self::OptionsScreenBackground => "optionsScreenBackground",
            Self::OptionsScreenBoard => "optionsScreenBoard",
            Self::OptionsScreenMusic => "optionsScreenMusic",
            Self::OptionsScreenEffects => "optionsScreenEffects",
            Self::OptionsScreenAnimation => "optionsScreenAnimation",
            Self::OptionsScreenHighDefinition => "optionsScreenHighDefinition",
            Self::OptionsScreenSpeed => "optionsScreenSpeed",
            Self::OptionsScreenBack => "optionsScreenBack",
            Self::OptionsScreenConfirm => "optionsScreenConfirm",
            Self::CommanderScreenBackground => "commanderScreenBackground",
            Self::CommanderScreenPortrait => "commanderScreenPortrait",
            Self::CommanderScreenInfoBoard => "commanderScreenInfoBoard",
            Self::CommanderScreenWoodenBox => "commanderScreenWoodenBox",
            Self::CommanderScreenIntroBoard => "commanderScreenIntroBoard",
            Self::CommanderScreenRankMedal => "commanderScreenRankMedal",
            Self::CommanderScreenWarMedals => "commanderScreenWarMedals",
            Self::CommanderScreenMedalCounter => "commanderScreenMedalCounter",
            Self::CommanderScreenUpgrade => "commanderScreenUpgrade",
            Self::CommanderScreenBack => "commanderScreenBack",
            Self::CountrySelectMap => "countrySelectMap",
            Self::CountrySelectFlags => "countrySelectFlags",
            Self::CountrySelectIntroBoard => "countrySelectIntroBoard",
            Self::CountrySelectList => "countrySelectList",
            Self::CountrySelectMedalCounter => "countrySelectMedalCounter",
            Self::CountrySelectBack => "countrySelectBack",
            Self::CountrySelectConfirm => "countrySelectConfirm",
            Self::CountrySelectNewBackground => "countrySelectNewBackground",
            Self::CountrySelectNewFlagStrip => "countrySelectNewFlagStrip",
            Self::CountrySelectNewPortrait => "countrySelectNewPortrait",
            Self::CountrySelectNewDescriptionBoard => "countrySelectNewDescriptionBoard",
            Self::CountrySelectNewDescriptionImage => "countrySelectNewDescriptionImage",
            Self::CountrySelectNewTitleText => "countrySelectNewTitleText",
            Self::CountrySelectNewDescriptionText => "countrySelectNewDescriptionText",
            Self::VictoryResultBackground => "victoryResultBackground",
            Self::VictoryResultBoard => "victoryResultBoard",
            Self::VictoryResultCommander => "victoryResultCommander",
            Self::VictoryResultRankStars => "victoryResultRankStars",
            Self::VictoryResultMedal => "victoryResultMedal",
            Self::VictoryResultBack => "victoryResultBack",
            Self::VictoryResultNext => "victoryResultNext",
            Self::VictoryResultRestart => "victoryResultRestart",
            Self::BattleIntroBoard => "battleIntroBoard",
            Self::BattleIntroConfirm => "battleIntroConfirm",
            Self::BattleIntroTitle => "battleIntroTitle",
            Self::BattleIntroAge => "battleIntroAge",
            Self::BattleIntroDescription => "battleIntroDescription",
            Self::BattleIntroVictory => "battleIntroVictory",
            Self::BattleIntroGreatVictory => "battleIntroGreatVictory",
            Self::CountrySelectVictoryText => "countrySelectVictoryText",
            Self::LoadingScreenBackground => "loadingScreenBackground",
            Self::LoadingScreenTitleDefault => "loadingScreenTitleDefault",
            Self::LoadingScreenTitleCn => "loadingScreenTitleCn",
            Self::LoadingScreenIndicatorDefault => "loadingScreenIndicatorDefault",
            Self::LoadingScreenIndicatorCn => "loadingScreenIndicatorCn",
            Self::LoadingScreenTip => "loadingScreenTip",
            Self::BankScreenBackground => "bankScreenBackground",
            Self::BankScreenTitle => "bankScreenTitle",
            Self::BankScreenMoney20 => "bankScreenMoney20",
            Self::BankScreenMoney100 => "bankScreenMoney100",
            Self::BankScreenIndustrial10 => "bankScreenIndustrial10",
            Self::BankScreenIndustrial50 => "bankScreenIndustrial50",
            Self::BankScreenAssetCounter => "bankScreenAssetCounter",
            Self::BankScreenMedalCounter => "bankScreenMedalCounter",
            Self::BankScreenMedalAdd => "bankScreenMedalAdd",
            Self::BankScreenTip => "bankScreenTip",
            Self::BankScreenBack => "bankScreenBack",
            Self::FloatingOverlayAutoPlayButton => "floatingOverlayAutoPlayButton",
            Self::FloatingOverlayDiplomacyButton => "floatingOverlayDiplomacyButton",
            Self::FloatingOverlayWarEventButton => "floatingOverlayWarEventButton",
            Self::FloatingOverlaySituationButton => "floatingOverlaySituationButton",
            Self::FloatingOverlaySituationBackground => "floatingOverlaySituationBackground",
            Self::FloatingOverlayAutoPlayBackground => "floatingOverlayAutoPlayBackground",
            Self::FloatingOverlayDiplomacyBackground => "floatingOverlayDiplomacyBackground",
            Self::FloatingOverlayWarEventBackground => "floatingOverlayWarEventBackground",
            Self::FloatingOverlayAutoPlayCloseButton => "floatingOverlayAutoPlayCloseButton",
            Self::FloatingOverlayDiplomacyCloseButton => "floatingOverlayDiplomacyCloseButton",
            Self::FloatingOverlayWarEventCloseButton => "floatingOverlayWarEventCloseButton",
            Self::FloatingOverlaySituationCloseButton => "floatingOverlaySituationCloseButton",
            Self::FloatingOverlayLlmJournalButton => "floatingOverlayLlmJournalButton",
            Self::FloatingOverlayLlmJournalBackground => "floatingOverlayLlmJournalBackground",
            Self::FloatingOverlayLlmJournalCloseButton => "floatingOverlayLlmJournalCloseButton",
            Self::FloatingOverlayCommandStatus => "floatingOverlayCommandStatus",
            Self::FloatingOverlayAutoPlayStatusBar => "floatingOverlayAutoPlayStatusBar",
        }
    }

    pub fn file_stem(self) -> &'static str {
        match self {
            Self::Round => "element_round",
            Self::Card => "element_card",
            Self::Pause => "element_pause",
            Self::Resources => "element_resources",
            Self::TileInfo => "element_tile_info",
            Self::ArmySelector => "element_army_selector",
            Self::RoundPopupBoard => "round_popup_board",
            Self::RoundPopupRoundText => "round_popup_round_text",
            Self::RoundPopupMoneyText => "round_popup_money_text",
            Self::RoundPopupIndustryText => "round_popup_industry_text",
            Self::RoundPopupMedals => "round_popup_medals",
            Self::RoundPopupBank => "round_popup_bank",
            Self::RoundPopupConfirm => "round_popup_confirm",
            Self::PausePopupBoard => "pause_popup_board",
            Self::PausePopupResume => "pause_popup_resume",
            Self::PausePopupSave => "pause_popup_save",
            Self::PausePopupOptions => "pause_popup_options",
            Self::PausePopupRestart => "pause_popup_restart",
            Self::PausePopupQuit => "pause_popup_quit",
            Self::SaveScreenBackground => "save_screen_background",
            Self::SaveScreenAutoSlot => "save_screen_auto_slot",
            Self::SaveScreenLeftTop => "save_screen_left_top",
            Self::SaveScreenLeftMiddle => "save_screen_left_middle",
            Self::SaveScreenLeftBottom => "save_screen_left_bottom",
            Self::SaveScreenRightTop => "save_screen_right_top",
            Self::SaveScreenRightMiddle => "save_screen_right_middle",
            Self::SaveScreenRightBottom => "save_screen_right_bottom",
            Self::SaveScreenBack => "save_screen_back",
            Self::SaveScreenConfirm => "save_screen_confirm",
            Self::OptionsScreenBackground => "options_screen_background",
            Self::OptionsScreenBoard => "options_screen_board",
            Self::OptionsScreenMusic => "options_screen_music",
            Self::OptionsScreenEffects => "options_screen_effects",
            Self::OptionsScreenAnimation => "options_screen_animation",
            Self::OptionsScreenHighDefinition => "options_screen_high_definition",
            Self::OptionsScreenSpeed => "options_screen_speed",
            Self::OptionsScreenBack => "options_screen_back",
            Self::OptionsScreenConfirm => "options_screen_confirm",
            Self::CommanderScreenBackground => "commander_screen_background",
            Self::CommanderScreenPortrait => "commander_screen_portrait",
            Self::CommanderScreenInfoBoard => "commander_screen_info_board",
            Self::CommanderScreenWoodenBox => "commander_screen_wooden_box",
            Self::CommanderScreenIntroBoard => "commander_screen_intro_board",
            Self::CommanderScreenRankMedal => "commander_screen_rank_medal",
            Self::CommanderScreenWarMedals => "commander_screen_war_medals",
            Self::CommanderScreenMedalCounter => "commander_screen_medal_counter",
            Self::CommanderScreenUpgrade => "commander_screen_upgrade",
            Self::CommanderScreenBack => "commander_screen_back",
            Self::CountrySelectMap => "country_select_map",
            Self::CountrySelectFlags => "country_select_flags",
            Self::CountrySelectIntroBoard => "country_select_intro_board",
            Self::CountrySelectList => "country_select_list",
            Self::CountrySelectMedalCounter => "country_select_medal_counter",
            Self::CountrySelectBack => "country_select_back",
            Self::CountrySelectConfirm => "country_select_confirm",
            Self::CountrySelectNewBackground => "country_select_new_background",
            Self::CountrySelectNewFlagStrip => "country_select_new_flag_strip",
            Self::CountrySelectNewPortrait => "country_select_new_portrait",
            Self::CountrySelectNewDescriptionBoard => "country_select_new_description_board",
            Self::CountrySelectNewDescriptionImage => "country_select_new_description_image",
            Self::CountrySelectNewTitleText => "country_select_new_title_text",
            Self::CountrySelectNewDescriptionText => "country_select_new_description_text",
            Self::VictoryResultBackground => "victory_result_background",
            Self::VictoryResultBoard => "victory_result_board",
            Self::VictoryResultCommander => "victory_result_commander",
            Self::VictoryResultRankStars => "victory_result_rank_stars",
            Self::VictoryResultMedal => "victory_result_medal",
            Self::VictoryResultBack => "victory_result_back",
            Self::VictoryResultNext => "victory_result_next",
            Self::VictoryResultRestart => "victory_result_restart",
            Self::BattleIntroBoard => "battle_intro_board",
            Self::BattleIntroConfirm => "battle_intro_confirm",
            Self::BattleIntroTitle => "battle_intro_title",
            Self::BattleIntroAge => "battle_intro_age",
            Self::BattleIntroDescription => "battle_intro_description",
            Self::BattleIntroVictory => "battle_intro_victory",
            Self::BattleIntroGreatVictory => "battle_intro_great_victory",
            Self::CountrySelectVictoryText => "country_select_victory_text",
            Self::LoadingScreenBackground => "loading_screen_background",
            Self::LoadingScreenTitleDefault => "loading_screen_title_default",
            Self::LoadingScreenTitleCn => "loading_screen_title_cn",
            Self::LoadingScreenIndicatorDefault => "loading_screen_indicator_default",
            Self::LoadingScreenIndicatorCn => "loading_screen_indicator_cn",
            Self::LoadingScreenTip => "loading_screen_tip",
            Self::BankScreenBackground => "bank_screen_background",
            Self::BankScreenTitle => "bank_screen_title",
            Self::BankScreenMoney20 => "bank_screen_money20",
            Self::BankScreenMoney100 => "bank_screen_money100",
            Self::BankScreenIndustrial10 => "bank_screen_industrial10",
            Self::BankScreenIndustrial50 => "bank_screen_industrial50",
            Self::BankScreenAssetCounter => "bank_screen_asset_counter",
            Self::BankScreenMedalCounter => "bank_screen_medal_counter",
            Self::BankScreenMedalAdd => "bank_screen_medal_add",
            Self::BankScreenTip => "bank_screen_tip",
            Self::BankScreenBack => "bank_screen_back",
            Self::FloatingOverlayAutoPlayButton => "floating_overlay_auto_play_button",
            Self::FloatingOverlayDiplomacyButton => "floating_overlay_diplomacy_button",
            Self::FloatingOverlayWarEventButton => "floating_overlay_war_event_button",
            Self::FloatingOverlaySituationButton => "floating_overlay_situation_button",
            Self::FloatingOverlaySituationBackground => "floating_overlay_situation_background",
            Self::FloatingOverlayAutoPlayBackground => "floating_overlay_auto_play_background",
            Self::FloatingOverlayDiplomacyBackground => "floating_overlay_diplomacy_background",
            Self::FloatingOverlayWarEventBackground => "floating_overlay_war_event_background",
            Self::FloatingOverlayAutoPlayCloseButton => "floating_overlay_auto_play_close_button",
            Self::FloatingOverlayDiplomacyCloseButton => "floating_overlay_diplomacy_close_button",
            Self::FloatingOverlayWarEventCloseButton => "floating_overlay_war_event_close_button",
            Self::FloatingOverlaySituationCloseButton => "floating_overlay_situation_close_button",
            Self::FloatingOverlayLlmJournalButton => "floating_overlay_llm_journal_button",
            Self::FloatingOverlayLlmJournalBackground => "floating_overlay_llm_journal_background",
            Self::FloatingOverlayLlmJournalCloseButton => "floating_overlay_llm_journal_close_button",
            Self::FloatingOverlayCommandStatus => "floating_overlay_command_status",
            Self::FloatingOverlayAutoPlayStatusBar => "floating_overlay_auto_play_status_bar",
        }
    }

    pub fn is_interface_screen(self) -> bool {
        matches!(
            self,
            Self::PausePopupBoard
                | Self::PausePopupResume
                | Self::PausePopupSave
                | Self::PausePopupOptions
                | Self::PausePopupRestart
                | Self::PausePopupQuit
                | Self::SaveScreenBackground
                | Self::SaveScreenAutoSlot
                | Self::SaveScreenLeftTop
                | Self::SaveScreenLeftMiddle
                | Self::SaveScreenLeftBottom
                | Self::SaveScreenRightTop
                | Self::SaveScreenRightMiddle
                | Self::SaveScreenRightBottom
                | Self::SaveScreenBack
                | Self::SaveScreenConfirm
                | Self::OptionsScreenBackground
                | Self::OptionsScreenBoard
                | Self::OptionsScreenMusic
                | Self::OptionsScreenEffects
                | Self::OptionsScreenAnimation
                | Self::OptionsScreenHighDefinition
                | Self::OptionsScreenSpeed
                | Self::OptionsScreenBack
                | Self::OptionsScreenConfirm
                | Self::CommanderScreenBackground
                | Self::CommanderScreenPortrait
                | Self::CommanderScreenInfoBoard
                | Self::CommanderScreenWoodenBox
                | Self::CommanderScreenIntroBoard
                | Self::CommanderScreenRankMedal
                | Self::CommanderScreenWarMedals
                | Self::CommanderScreenMedalCounter
                | Self::CommanderScreenUpgrade
                | Self::CommanderScreenBack
                | Self::CountrySelectMap
                | Self::CountrySelectFlags
                | Self::CountrySelectIntroBoard
                | Self::CountrySelectList
                | Self::CountrySelectMedalCounter
                | Self::CountrySelectBack
                | Self::CountrySelectConfirm
                | Self::CountrySelectNewBackground
                | Self::CountrySelectNewFlagStrip
                | Self::CountrySelectNewPortrait
                | Self::CountrySelectNewDescriptionBoard
                | Self::CountrySelectNewDescriptionImage
                | Self::CountrySelectNewTitleText
                | Self::CountrySelectNewDescriptionText
                | Self::VictoryResultBackground
                | Self::VictoryResultBoard
                | Self::VictoryResultCommander
                | Self::VictoryResultRankStars
                | Self::VictoryResultMedal
                | Self::VictoryResultBack
                | Self::VictoryResultNext
                | Self::VictoryResultRestart
                | Self::BattleIntroBoard
                | Self::BattleIntroConfirm
                | Self::BattleIntroTitle
                | Self::BattleIntroAge
                | Self::BattleIntroDescription
                | Self::BattleIntroVictory
                | Self::BattleIntroGreatVictory
                | Self::CountrySelectVictoryText
                | Self::LoadingScreenBackground
                | Self::LoadingScreenTitleDefault
                | Self::LoadingScreenTitleCn
                | Self::LoadingScreenIndicatorDefault
                | Self::LoadingScreenIndicatorCn
                | Self::LoadingScreenTip
                | Self::BankScreenBackground
                | Self::BankScreenTitle
                | Self::BankScreenMoney20
                | Self::BankScreenMoney100
                | Self::BankScreenIndustrial10
                | Self::BankScreenIndustrial50
                | Self::BankScreenAssetCounter
                | Self::BankScreenMedalCounter
                | Self::BankScreenMedalAdd
                | Self::BankScreenTip
                | Self::BankScreenBack
                | Self::FloatingOverlayAutoPlayButton
                | Self::FloatingOverlayDiplomacyButton
                | Self::FloatingOverlayWarEventButton
                | Self::FloatingOverlaySituationButton
                | Self::FloatingOverlaySituationBackground
                | Self::FloatingOverlayAutoPlayBackground
                | Self::FloatingOverlayDiplomacyBackground
                | Self::FloatingOverlayWarEventBackground
                | Self::FloatingOverlayAutoPlayCloseButton
                | Self::FloatingOverlayDiplomacyCloseButton
                | Self::FloatingOverlayWarEventCloseButton
                | Self::FloatingOverlaySituationCloseButton
                | Self::FloatingOverlayLlmJournalButton
                | Self::FloatingOverlayLlmJournalBackground
                | Self::FloatingOverlayLlmJournalCloseButton
                | Self::FloatingOverlayCommandStatus
                | Self::FloatingOverlayAutoPlayStatusBar
        )
    }

    pub fn is_loading_screen(self) -> bool {
        matches!(
            self,
            Self::LoadingScreenBackground
                | Self::LoadingScreenTitleDefault
                | Self::LoadingScreenTitleCn
                | Self::LoadingScreenIndicatorDefault
                | Self::LoadingScreenIndicatorCn
                | Self::LoadingScreenTip
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudRect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudVariantLayouts {
    pub normal: CanonicalMainHudRect,
    pub wide: CanonicalMainHudRect,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudElement {
    pub visible: bool,
    pub asset: String,
    pub layouts: CanonicalMainHudVariantLayouts,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountrySelectNewPage {
    #[serde(default = "default_country_select_new_star_count")]
    pub star_count: u8,
    #[serde(default)]
    pub description_text: String,
    #[serde(default = "default_country_select_new_description_visible")]
    pub description_visible: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub countries: Vec<CanonicalCountrySelectContent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountrySelectContentTarget {
    pub conquest_index: u32,
    pub country_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountrySelectContent {
    pub conquest_index: u32,
    pub country_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub portrait: String,
    #[serde(default)]
    pub description_image: String,
}

fn default_country_select_new_star_count() -> u8 {
    3
}

fn default_country_select_new_description_visible() -> bool {
    true
}

impl Default for CanonicalCountrySelectNewPage {
    fn default() -> Self {
        Self {
            star_count: default_country_select_new_star_count(),
            description_text: String::new(),
            description_visible: default_country_select_new_description_visible(),
            countries: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalFloatingOverlaySettings {
    #[serde(default = "default_floating_overlay_enabled")]
    pub auto_play: bool,
    #[serde(default = "default_floating_overlay_enabled")]
    pub diplomacy: bool,
    #[serde(default = "default_floating_overlay_enabled")]
    pub war_event: bool,
    #[serde(default = "default_floating_overlay_enabled")]
    pub situation: bool,
    #[serde(default = "default_floating_overlay_enabled")]
    pub llm_journal: bool,
}

fn default_floating_overlay_enabled() -> bool {
    true
}

impl Default for CanonicalFloatingOverlaySettings {
    fn default() -> Self {
        Self {
            auto_play: default_floating_overlay_enabled(),
            diplomacy: default_floating_overlay_enabled(),
            war_event: default_floating_overlay_enabled(),
            situation: default_floating_overlay_enabled(),
            llm_journal: default_floating_overlay_enabled(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudElements {
    pub round: CanonicalMainHudElement,
    pub card: CanonicalMainHudElement,
    pub pause: CanonicalMainHudElement,
    pub resources: CanonicalMainHudElement,
    pub tile_info: CanonicalMainHudElement,
    pub army_selector: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_board")]
    pub round_popup_board: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_round_text")]
    pub round_popup_round_text: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_money_text")]
    pub round_popup_money_text: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_industry_text")]
    pub round_popup_industry_text: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_medals")]
    pub round_popup_medals: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_bank")]
    pub round_popup_bank: CanonicalMainHudElement,
    #[serde(default = "default_round_popup_confirm")]
    pub round_popup_confirm: CanonicalMainHudElement,
}

fn round_popup_element(x: u16, y: u16, width: u16, height: u16) -> CanonicalMainHudElement {
    let rect = CanonicalMainHudRect {
        x,
        y,
        width,
        height,
    };
    CanonicalMainHudElement {
        visible: true,
        asset: String::new(),
        layouts: CanonicalMainHudVariantLayouts {
            normal: rect.clone(),
            wide: rect,
        },
    }
}

fn variant_element(
    normal: CanonicalMainHudRect,
    wide: CanonicalMainHudRect,
) -> CanonicalMainHudElement {
    CanonicalMainHudElement {
        visible: true,
        asset: String::new(),
        layouts: CanonicalMainHudVariantLayouts { normal, wide },
    }
}

pub fn default_round_popup_board() -> CanonicalMainHudElement {
    round_popup_element(0, 0, 193, 282)
}

pub fn default_round_popup_round_text() -> CanonicalMainHudElement {
    round_popup_element(47, 45, 82, 19)
}

pub fn default_round_popup_money_text() -> CanonicalMainHudElement {
    round_popup_element(77, 108, 29, 19)
}

pub fn default_round_popup_industry_text() -> CanonicalMainHudElement {
    round_popup_element(77, 135, 20, 19)
}

pub fn default_round_popup_medals() -> CanonicalMainHudElement {
    round_popup_element(33, 180, 144, 24)
}

pub fn default_round_popup_bank() -> CanonicalMainHudElement {
    round_popup_element(10, 237, 64, 32)
}

pub fn default_round_popup_confirm() -> CanonicalMainHudElement {
    round_popup_element(117, 237, 64, 32)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudLayout {
    pub version: u8,
    pub elements: CanonicalMainHudElements,
    #[serde(default = "default_interface_screen_elements")]
    pub interface_screens: BTreeMap<String, CanonicalMainHudElement>,
    #[serde(default)]
    pub country_select_new_page: CanonicalCountrySelectNewPage,
    #[serde(default)]
    pub floating_overlay: CanonicalFloatingOverlaySettings,
}

pub fn default_interface_screen_elements() -> BTreeMap<String, CanonicalMainHudElement> {
    let mut elements = BTreeMap::new();
    let mut insert = |id: MainHudElementId, x, y, width, height| {
        elements.insert(
            id.protocol_name().to_owned(),
            round_popup_element(x, y, width, height),
        );
    };

    insert(MainHudElementId::PausePopupBoard, 223, 31, 197, 299);
    insert(MainHudElementId::PausePopupResume, 260, 90, 117, 40);
    insert(MainHudElementId::PausePopupSave, 260, 133, 117, 40);
    insert(MainHudElementId::PausePopupOptions, 260, 176, 117, 40);
    insert(MainHudElementId::PausePopupRestart, 260, 219, 117, 40);
    insert(MainHudElementId::PausePopupQuit, 260, 262, 117, 40);

    insert(MainHudElementId::SaveScreenBackground, 0, 0, 640, 360);
    insert(MainHudElementId::SaveScreenAutoSlot, 259, 51, 123, 232);
    insert(MainHudElementId::SaveScreenLeftTop, 47, 13, 204, 97);
    insert(MainHudElementId::SaveScreenLeftMiddle, 47, 118, 204, 97);
    insert(MainHudElementId::SaveScreenLeftBottom, 47, 223, 204, 97);
    insert(MainHudElementId::SaveScreenRightTop, 389, 13, 204, 97);
    insert(MainHudElementId::SaveScreenRightMiddle, 389, 118, 204, 97);
    insert(MainHudElementId::SaveScreenRightBottom, 389, 223, 204, 97);
    insert(MainHudElementId::SaveScreenBack, 0, 327, 34, 33);
    insert(MainHudElementId::SaveScreenConfirm, 606, 327, 34, 33);

    insert(MainHudElementId::OptionsScreenBackground, 0, 0, 640, 360);
    insert(MainHudElementId::OptionsScreenBoard, 33, 0, 575, 314);
    insert(MainHudElementId::OptionsScreenMusic, 122, 50, 165, 75);
    insert(MainHudElementId::OptionsScreenEffects, 347, 50, 165, 75);
    insert(MainHudElementId::OptionsScreenAnimation, 147, 142, 291, 32);
    insert(MainHudElementId::OptionsScreenHighDefinition, 147, 178, 291, 32);
    insert(MainHudElementId::OptionsScreenSpeed, 150, 225, 350, 45);
    insert(MainHudElementId::OptionsScreenBack, 0, 327, 34, 33);
    insert(MainHudElementId::OptionsScreenConfirm, 606, 327, 34, 33);

    insert(MainHudElementId::CommanderScreenBackground, 0, 0, 640, 360);
    insert(MainHudElementId::CommanderScreenPortrait, 0, 6, 240, 354);
    insert(MainHudElementId::CommanderScreenInfoBoard, 235, 0, 396, 173);
    insert(MainHudElementId::CommanderScreenWoodenBox, 274, 179, 334, 181);
    insert(MainHudElementId::CommanderScreenIntroBoard, 280, 20, 240, 113);
    insert(MainHudElementId::CommanderScreenRankMedal, 283, 188, 102, 135);
    insert(MainHudElementId::CommanderScreenWarMedals, 390, 178, 188, 142);
    insert(MainHudElementId::CommanderScreenMedalCounter, 40, 330, 116, 30);
    insert(MainHudElementId::CommanderScreenUpgrade, 121, 330, 35, 30);
    insert(MainHudElementId::CommanderScreenBack, 0, 327, 34, 33);

    insert(MainHudElementId::CountrySelectMap, 0, 0, 640, 360);
    insert(MainHudElementId::CountrySelectFlags, 0, 0, 640, 360);
    
    
    insert(MainHudElementId::CountrySelectIntroBoard, 548, 0, 92, 360);
    insert(MainHudElementId::CountrySelectList, 548, 0, 92, 327);
    insert(MainHudElementId::CountrySelectMedalCounter, 40, 330, 116, 30);
    insert(MainHudElementId::CountrySelectBack, 0, 327, 34, 33);
    insert(MainHudElementId::CountrySelectConfirm, 606, 327, 34, 33);
    insert(MainHudElementId::CountrySelectNewBackground, 0, 0, 640, 360);
    insert(MainHudElementId::CountrySelectNewFlagStrip, 0, 0, 640, 132);
    insert(MainHudElementId::CountrySelectNewPortrait, 22, 148, 204, 172);
    insert(MainHudElementId::CountrySelectNewDescriptionBoard, 238, 148, 384, 172);
    insert(MainHudElementId::CountrySelectNewDescriptionImage, 258, 164, 132, 112);
    insert(MainHudElementId::CountrySelectNewTitleText, 262, 164, 332, 22);
    insert(MainHudElementId::CountrySelectNewDescriptionText, 262, 194, 332, 114);
    insert(MainHudElementId::VictoryResultBackground, 0, 0, 640, 360);
    insert(MainHudElementId::VictoryResultBoard, 257, 0, 383, 306);
    insert(MainHudElementId::VictoryResultCommander, 0, 6, 241, 354);
    insert(MainHudElementId::VictoryResultRankStars, 413, 141, 69, 21);
    insert(MainHudElementId::VictoryResultMedal, 541, 142, 18, 87);
    insert(MainHudElementId::VictoryResultBack, 0, 326, 36, 34);
    insert(MainHudElementId::VictoryResultNext, 604, 326, 36, 34);
    insert(MainHudElementId::VictoryResultRestart, 265, 315, 110, 38);
    insert(MainHudElementId::BattleIntroBoard, 0, 0, 480, 320);
    insert(MainHudElementId::BattleIntroConfirm, 206, 280, 68, 36);
    insert(MainHudElementId::BattleIntroTitle, 58, 38, 364, 24);
    insert(MainHudElementId::BattleIntroAge, 201, 72, 78, 18);
    insert(MainHudElementId::BattleIntroDescription, 70, 88, 340, 80);
    insert(MainHudElementId::BattleIntroVictory, 185, 210, 225, 22);
    insert(MainHudElementId::BattleIntroGreatVictory, 185, 240, 225, 22);
    insert(MainHudElementId::CountrySelectVictoryText, 170, 314, 360, 26);
    let rect = |x, y, width, height| CanonicalMainHudRect {
        x,
        y,
        width,
        height,
    };
    let mut insert_loading = |
        id: MainHudElementId,
        normal: CanonicalMainHudRect,
        wide: CanonicalMainHudRect,
    | {
        elements.insert(id.protocol_name().to_owned(), variant_element(normal, wide));
    };
    insert_loading(
        MainHudElementId::LoadingScreenBackground,
        rect(0, 0, 480, 320),
        rect(0, 0, 1024, 768),
    );
    insert_loading(
        MainHudElementId::LoadingScreenTitleDefault,
        rect(0, 0, 214, 59),
        rect(0, 0, 428, 118),
    );
    insert_loading(
        MainHudElementId::LoadingScreenTitleCn,
        rect(0, 0, 214, 59),
        rect(0, 0, 428, 118),
    );
    insert_loading(
        MainHudElementId::LoadingScreenIndicatorDefault,
        rect(394, 300, 78, 11),
        rect(850, 730, 156, 22),
    );
    insert_loading(
        MainHudElementId::LoadingScreenIndicatorCn,
        rect(394, 300, 78, 11),
        rect(850, 730, 156, 22),
    );
    insert_loading(
        MainHudElementId::LoadingScreenTip,
        rect(30, 150, 420, 90),
        rect(50, 370, 924, 180),
    );
    let mut insert_bank = |id: MainHudElementId, x, y, width, height| {
        elements.insert(
            id.protocol_name().to_owned(),
            round_popup_element(x, y, width, height),
        );
    };
    insert_bank(MainHudElementId::BankScreenBackground, 0, 0, 640, 360);
    insert_bank(MainHudElementId::BankScreenTitle, 291, 79, 54, 22);
    insert_bank(MainHudElementId::BankScreenMoney20, 165, 123, 110, 35);
    insert_bank(MainHudElementId::BankScreenMoney100, 363, 123, 110, 35);
    insert_bank(MainHudElementId::BankScreenIndustrial10, 165, 179, 110, 35);
    insert_bank(MainHudElementId::BankScreenIndustrial50, 363, 179, 110, 35);
    insert_bank(MainHudElementId::BankScreenAssetCounter, 0, 0, 114, 33);
    insert_bank(MainHudElementId::BankScreenMedalCounter, 41, 334, 79, 26);
    insert_bank(MainHudElementId::BankScreenMedalAdd, 121, 332, 36, 28);
    insert_bank(MainHudElementId::BankScreenTip, 220, 241, 200, 21);
    insert_bank(MainHudElementId::BankScreenBack, 0, 326, 36, 34);
    insert_bank(MainHudElementId::FloatingOverlayAutoPlayButton, 588, 64, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayDiplomacyButton, 588, 124, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayWarEventButton, 588, 184, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlaySituationButton, 588, 244, 52, 52);
    insert_bank(
        MainHudElementId::FloatingOverlaySituationBackground,
        0,
        0,
        640,
        360,
    );
    insert_bank(MainHudElementId::FloatingOverlayCommandStatus, 155, 159, 330, 42);
    insert_bank(MainHudElementId::FloatingOverlayAutoPlayStatusBar, 125, 18, 390, 34);
    insert_bank(MainHudElementId::FloatingOverlayAutoPlayBackground, 0, 0, 640, 360);
    insert_bank(MainHudElementId::FloatingOverlayDiplomacyBackground, 0, 0, 640, 360);
    insert_bank(MainHudElementId::FloatingOverlayWarEventBackground, 0, 0, 640, 360);
    insert_bank(MainHudElementId::FloatingOverlayAutoPlayCloseButton, 0, 0, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayDiplomacyCloseButton, 0, 0, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayWarEventCloseButton, 0, 0, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlaySituationCloseButton, 0, 0, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayLlmJournalButton, 588, 304, 52, 52);
    insert_bank(MainHudElementId::FloatingOverlayLlmJournalBackground, 230, 8, 402, 344);
    insert_bank(MainHudElementId::FloatingOverlayLlmJournalCloseButton, 0, 0, 52, 52);
    if let Some(image) =
        elements.get_mut(MainHudElementId::CountrySelectNewDescriptionImage.protocol_name())
    {
        image.visible = false;
    }
    if let Some(intro) =
        elements.get_mut(MainHudElementId::CommanderScreenIntroBoard.protocol_name())
    {
        intro.visible = false;
    }
    if let Some(upgrade) =
        elements.get_mut(MainHudElementId::CommanderScreenUpgrade.protocol_name())
    {
        upgrade.visible = false;
    }
    elements
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudAsset {
    pub path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: u64,
    pub sha256: String,
    #[serde(default)]
    pub referenced_by: Vec<MainHudElementId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainHudProject {
    pub initialized: bool,
    pub layout: CanonicalMainHudLayout,
    #[serde(default)]
    pub assets: Vec<CanonicalMainHudAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MainHudProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMainHudProject,
}
