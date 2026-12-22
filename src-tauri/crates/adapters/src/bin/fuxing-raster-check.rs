use adapters::*;
use std::{collections::BTreeSet, fs, path::{Path,PathBuf}};

fn names(root: &Path, current: &Path, output: &mut BTreeSet<String>) {
    for entry in fs::read_dir(current).unwrap() {
        let entry=entry.unwrap(); let path=entry.path();
        assert!(!entry.file_type().unwrap().is_symlink());
        if path.is_dir() { names(root,&path,output); }
        else { output.insert(path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\',"/")); }
    }
}

fn write_atlases(root: &Path, result: NativeRasterStateFiles) -> usize {
    fs::create_dir(root).unwrap();
    let count=result.atlas_files.len();
    for item in result.atlas_files { fs::write(root.join(item.relative_path),item.bytes).unwrap(); }
    count
}

fn main() {
    let args:Vec<_>=std::env::args().skip(1).collect();
    assert!(args.len()==2 || args.len()==3,"fuxing-raster-check <verified-native-root> <new-output> [--resume-resize]");
    let resume=args.get(2).is_some_and(|value| value=="--resume-resize");
    assert!(args.len()==2 || resume);
    let source=PathBuf::from(&args[0]);let output=PathBuf::from(&args[1]);
    if resume { assert!(output.join("raster").is_dir() && !output.join("resize").exists()); }
    else { assert!(!output.exists());fs::create_dir_all(&output).unwrap(); }
    let manifest:NativePackageManifestV3=serde_json::from_slice(&fs::read(source.join("manifest.json")).unwrap()).unwrap();
    validate_native_package_manifest_v3(&manifest).unwrap();
    let maps=load_verified_native_package_working_copy(&source,&manifest).unwrap();
    assert_eq!(maps.len(),1);let map=&maps[0];assert_eq!(map.areas.len(),2190);
    let mut entry_names=BTreeSet::new();names(&source,&source,&mut entry_names);
    let contract=NativePackageContract::V3 { manifest,entry_names };
    let raster_files=if resume { fs::read_dir(output.join("raster")).unwrap().count() } else {
        let raster=encode_native_raster_state(&source,&contract,map,map,&[649,1502]).unwrap();
        write_atlases(&output.join("raster"),raster)
    };
    assert!(raster_files<=4,"Only the two affected pages should be encoded");
    println!("raster files={raster_files}");
    let resize=encode_native_map_resize_state(&source,&contract,map,map,&map.areas.keys().copied().collect::<Vec<_>>()).unwrap();
    let resize_files=write_atlases(&output.join("resize"),resize);
    fs::write(output.join("encoding.json"),serde_json::to_vec_pretty(&serde_json::json!({
        "areas":2190,"rasterFiles":raster_files,"resizeFiles":resize_files,
        "sourceUnmodified":true,"independentPixelComparisonPending":true
    })).unwrap()).unwrap();
    println!("resize files={resize_files}");
}
