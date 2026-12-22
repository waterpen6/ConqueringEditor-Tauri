use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/AssetBitmapLoader.java",
        before: &[r####"    private AssetBitmapLoader() {}"####],
        after: r####"    private AssetBitmapLoader() {}

    static InputStream openCompatible(Context context, String path) throws IOException {
        try {
            return context.getAssets().open(path);
        } catch (java.io.FileNotFoundException missing) {
            String alternate;
            if (path.endsWith(".webp")) {
                alternate = path.substring(0, path.length() - 5) + ".png";
            } else if (path.endsWith(".png")) {
                alternate = path.substring(0, path.length() - 4) + ".webp";
            } else {
                throw missing;
            }
            try {
                return context.getAssets().open(alternate);
            } catch (java.io.FileNotFoundException alsoMissing) {
                missing.addSuppressed(alsoMissing);
                throw missing;
            }
        }
    }"####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/AssetBitmapLoader.java",
        before: &[r####"        try (InputStream input = context.getAssets().open(path)) {
            BitmapFactory.decodeStream(input, null, bounds);"####],
        after: r####"        try (InputStream input = openCompatible(context, path)) {
            BitmapFactory.decodeStream(input, null, bounds);"####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/AssetBitmapLoader.java",
        before: &[r####"        try (InputStream input = context.getAssets().open(path)) {
            Bitmap bitmap = BitmapFactory.decodeStream(input, null, options);"####],
        after: r####"        try (InputStream input = openCompatible(context, path)) {
            Bitmap bitmap = BitmapFactory.decodeStream(input, null, options);"####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/ChainActionMenuAssets.java",
        before: &[r####"        try (InputStream boardInput = context.getAssets().open("board_intro@2x.webp");
             InputStream atlasInput = context.getAssets().open("ui1_hd.webp")) {"####],
        after: r####"        try (InputStream boardInput = AssetBitmapLoader.openCompatible(context, "board_intro@2x.webp");
             InputStream atlasInput = AssetBitmapLoader.openCompatible(context, "ui1_hd.webp")) {"####,
    },
];

