use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &["    private static boolean modelBattle;\n"],
        after: "    private static boolean modelBattle;\n    static synchronized boolean isModelBattle() { return modelBattle; }\n",
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/ChainActionMenuBaseView.java",
        before: &["    protected boolean hasEnabledOptions() {\n        return enabledOptionsMask != 0;\n    }"],
        after: "    protected boolean hasEnabledOptions() {\n        return enabledOptionCount() != 0;\n    }",
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/ChainActionMenuBaseView.java",
        before: &["    protected boolean isOptionEnabled(int option) {\n        if (option < 0 || option >= OPTION_COUNT) return false;\n        return (enabledOptionsMask & (1 << option)) != 0;\n    }"],
        after: "    protected boolean isOptionEnabled(int option) {\n        if (option < 0 || option >= OPTION_COUNT) return false;\n        if (option == OPTION_LLM_JOURNAL && !LlmCommander.isModelBattle()) return false;\n        return (enabledOptionsMask & (1 << option)) != 0;\n    }",
    },
];
