use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"    }
    public static synchronized void prepareBattle(long ticket, boolean resumeSaved) {
        final Activity activity = host.get();
        if (activity == null || activity.isFinishing()) { nativeBattleChoice(ticket, false, resumeSaved); return; }
"############], after: r############"    }
    public static synchronized void prepareBattle(long ticket, boolean resumeSaved) {
        prepareBattle(ticket, resumeSaved, false);
    }
    private static native void nativeSpectatorExit();
    public static synchronized void showSpectatorResult() {
        final Activity activity = host.get();
        final long battle = battleEpoch;
        if (activity == null || activity.isFinishing()) return;
        activity.runOnUiThread(() -> {
            synchronized (LlmCommander.class) {
                if (battle != battleEpoch || host.get() != activity || activity.isFinishing()) return;
                dismissBattleDialog();
                battleDialog = new LlmBattleDialog(activity);
                battleDialog.show();
                battleDialog.present("看海结束", "本局已结束，场上已没有相互对立的存活阵营。", "返回主菜单", () -> {
                    synchronized (LlmCommander.class) {
                        if (battle != battleEpoch) return;
                        dismissBattleDialog(); nativeSpectatorExit();
                    }
                }, null, null);
            }
        });
    }
    public static synchronized void prepareBattle(long ticket, boolean resumeSaved, boolean spectator) {
        final Activity activity = host.get();
        if (activity == null || activity.isFinishing()) { nativeBattleChoice(ticket, false, resumeSaved); return; }
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"                        finishEntry(ticket, false, resumeSaved); return;
                    }
                    battleDialog = new LlmBattleDialog(activity);
                    battleDialog.show();
                    if (!error.isEmpty()) {
                        if (resumeSaved) finishEntry(ticket, false, true); else entryUnavailable(ticket, error);
                        return;
                    }
                    battleDialog.present(resumeSaved ? "恢复大模型指挥" : "对战方式", resumeSaved
                                    ? "正在连接大模型，恢复本局指挥…\n将沿用存档中的战略记忆、军令与当前战况。"
                                    : "正在检查大模型是否可用…\n你也可以直接使用本地 AI 进入对局。",
                            "使用本地 AI", () -> finishEntry(ticket, false), null, null);
                    final LlmConnection connection = new LlmConnection(); client = connection;
                    final long epoch = generation;
"############], after: r############"                        finishEntry(ticket, false, resumeSaved); return;
                    }
                    if (!spectator || resumeSaved) {
                        battleDialog = new LlmBattleDialog(activity);
                        battleDialog.show();
                    }
                    if (!error.isEmpty()) {
                        if (resumeSaved) finishEntry(ticket, false, true);
                        else if (spectator) finishEntry(ticket, false);
                        else entryUnavailable(ticket, error);
                        return;
                    }
                    if (battleDialog != null) battleDialog.present(resumeSaved ? "恢复大模型指挥" : "对战方式", resumeSaved
                                    ? "正在连接大模型，恢复本局指挥…\n将沿用存档中的战略记忆、军令与当前战况。"
                                    : "正在检查大模型是否可用…\n你也可以直接使用本地 AI 进入对局。",
                            spectator && resumeSaved ? "继续等待" : "使用本地 AI", spectator && resumeSaved ? () -> {} : () -> finishEntry(ticket, false), null, null);
                    final LlmConnection connection = new LlmConnection(); client = connection;
                    final long epoch = generation;
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"                                        android.util.Log.w("LlmCommander", "saved battle connection pending: " + reason);
                                        finishEntry(ticket, false, true);
                                    } else entryUnavailable(ticket, reason);
                                    return;
"############], after: r############"                                        android.util.Log.w("LlmCommander", "saved battle connection pending: " + reason);
                                        finishEntry(ticket, false, true);
                                    } else if (spectator) {
                                        connected = false; nativeConnection(false); finishEntry(ticket, false);
                                    } else entryUnavailable(ticket, reason);
                                    return;
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"                                connected = true; nativeConnection(true);
                                if (resumeSaved) { finishEntry(ticket, true); return; }
                                battleDialog.present("启用大模型对战？", "大模型已连接。本局是否由大模型逐支指挥其他国家的部队？\n每回合可能多次请求并使用服务额度。连接中断时保留当前回合，恢复后继续指挥。",
                                        "使用本地 AI", () -> finishEntry(ticket, false), "启用大模型", () -> finishEntry(ticket, true));
                            }
"############], after: r############"                                connected = true; nativeConnection(true);
                                if (resumeSaved) { finishEntry(ticket, true); return; }
                                if (battleDialog == null) { battleDialog = new LlmBattleDialog(activity); battleDialog.show(); }
                                battleDialog.present(spectator ? "看海模式 · 选择 AI" : "启用大模型对战？", (spectator ? "大模型已连接。请选择本局所有国家的指挥方式，你将作为旁观者观看整局。" : "大模型已连接。本局是否由大模型逐支指挥其他国家的部队？") + "\n每回合可能多次请求并使用服务额度。连接中断时保留当前回合，恢复后继续指挥。",
                                        "使用本地 AI", () -> finishEntry(ticket, false), "启用大模型", () -> finishEntry(ticket, true));
                            }
"############ },
];
