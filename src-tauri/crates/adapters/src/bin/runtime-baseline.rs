use std::{collections::BTreeMap, fs, path::Path};
use sha2::{Digest, Sha256};

const CONTRACTS: &[&str] = &[
    "build.gradle", "settings.gradle", "app/build.gradle",
    "gradle/wrapper/gradle-wrapper.properties", "app/src/main/AndroidManifest.xml",
    "app/src/simulation/AndroidManifest.xml",
];

fn hash(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

fn collect(root: &Path, path: &Path, files: &mut BTreeMap<String, String>) {
    let metadata = fs::symlink_metadata(path).expect("runtime metadata");
    assert!(!metadata.file_type().is_symlink(), "runtime baseline cannot follow links");
    if metadata.is_dir() {
        for entry in fs::read_dir(path).expect("runtime directory") {
            collect(root, &entry.expect("runtime entry").path(), files);
        }
    } else {
        assert!(metadata.is_file(), "runtime baseline requires ordinary files");
        files.insert(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"),
                     hash(&fs::read(path).expect("runtime bytes")));
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 3, "runtime-baseline <reviewed-project> <frozen-template> <new-output-json>");
    let project = Path::new(&args[0]);
    let template = Path::new(&args[1]);
    let output = Path::new(&args[2]);
    let mut files = BTreeMap::new();
    for relative in ["app/src/main/cpp", "app/src/main/java", "app/src/simulation/java",
                     "app/libs", "app/proguard-rules.pro"] {
        collect(template, &template.join(relative), &mut files);
    }
    if template.join("GAME_PROJECT_VERSION").exists() {
        collect(template, &template.join("GAME_PROJECT_VERSION"), &mut files);
    }
    let mut contracts = BTreeMap::new();
    for relative in CONTRACTS {
        let digest = |root: &Path| {
            let bytes = fs::read(root.join(relative)).expect("build contract file");
            let tokens = adapters::runtime_build_contract(relative, &bytes).expect("valid build contract");
            hash(&serde_json::to_vec(&tokens).unwrap())
        };
        contracts.insert(relative, serde_json::json!({"template":digest(template), "installed":digest(project)}));
    }
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({
        "schemaVersion":1, "templateFiles":files, "buildContracts":contracts,
    })).unwrap();
    fs::create_dir_all(output.parent().unwrap()).expect("baseline directory");
    use std::io::Write;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(output)
        .expect("baseline must be a new file; never replace an established merge base");
    file.write_all(&bytes).expect("baseline write");
    file.sync_all().expect("baseline flush");
    assert_eq!(fs::read(output).unwrap(), bytes);
    println!("{}: {} template files, {} contracts; read-back verified", output.display(), files.len(), contracts.len());
}
