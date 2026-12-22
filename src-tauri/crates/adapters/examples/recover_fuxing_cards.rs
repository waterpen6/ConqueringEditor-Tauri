

use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};
use image::{GenericImage, GenericImageView, RgbaImage};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn hash(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn number(entry: &Value, key: &str) -> u32 {
    entry["attributes"][key].as_str().unwrap().parse().unwrap()
}
fn crop(image: &RgbaImage, entry: &Value) -> RgbaImage {
    image.view(number(entry,"x"), number(entry,"y"), number(entry,"w"), number(entry,"h")).to_image()
}
fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn main() {
    let args = std::env::args().skip(1).map(PathBuf::from).collect::<Vec<_>>();
    assert_eq!(args.len(), 4, "recover_fuxing_cards <original-project> <stage-project> <analysis-dir> <transaction-dir>");
    let (original, stage, analysis, output) = (&args[0], &args[1], &args[2], &args[3]);
    assert_ne!(fs::canonicalize(original).unwrap(), fs::canonicalize(stage).unwrap());
    let report: Value = serde_json::from_slice(&fs::read(analysis.join("card-atlas-comparison.json")).unwrap()).unwrap();
    let archived = &report["archives"][1];
    let current = image::open(original.join("app/src/main/assets/cardtex_hd.png")).unwrap().to_rgba8();
    let archive = image::open(analysis.join("archive-source/assets-复兴/cardtex_hd.png")).unwrap().to_rgba8();
    let original_descriptor = fs::read(original.join("app/src/main/assets/cardtex_hd.xml")).unwrap();
    let descriptor = std::str::from_utf8(&original_descriptor).unwrap();
    assert_eq!(descriptor.matches("</Images>").count(), 1);
    for (name, entry) in report["current"]["entries"].as_object().unwrap() {
        assert_eq!(hash(crop(&current, entry).as_raw()), entry["pixelsSha256"].as_str().unwrap(), "current sprite changed: {name}");
    }
    let mut names = archived["recovered"].as_array().unwrap().iter().map(|v|v.as_str().unwrap()).collect::<Vec<_>>();
    names.sort_by_key(|name| (std::cmp::Reverse(number(&archived["entries"][name], "h")), *name));
    let (mut x, mut y, mut row) = (1u32, current.height()+1, 0u32);
    let mut positions = BTreeMap::new();
    let mut unique = BTreeMap::new();
    for name in &names {
        assert!(report["current"]["entries"].get(name).is_none(), "restoration must not replace {name}");
        let entry = &archived["entries"][name];
        let (w,h) = (number(entry,"w"),number(entry,"h"));
        assert!(w>0 && h>0 && w+2<=current.width());
        let pixels = crop(&archive, entry);
        let digest = hash(pixels.as_raw());
        assert_eq!(digest, entry["pixelsSha256"].as_str().unwrap(), "archive changed: {name}");
        let identity = (w,h,digest);
        let position = if let Some(&position) = unique.get(&identity) { position } else {
            if x+w+1>current.width() { x=1; y+=row+1; row=0; }
            let position = (x,y);
            x+=w+1; row=row.max(h);
            unique.insert(identity, position);
            position
        };
        positions.insert(*name, position);
    }
    let height = y+row+1;
    assert!(height<=8192 && u64::from(height)*u64::from(current.width())<=64*1024*1024);
    let mut restored = RgbaImage::new(current.width(), height);
    restored.copy_from(&current,0,0).unwrap();
    let mut declarations = String::new();
    for name in &names {
        let entry = &archived["entries"][name];
        let (x,y) = positions[name];
        restored.copy_from(&crop(&archive,entry),x,y).unwrap();
        declarations.push_str("    <Image");
        for (key,value) in entry["attributes"].as_object().unwrap() {
            let value = match key.as_str() { "x"=>x.to_string(), "y"=>y.to_string(), _=>value.as_str().unwrap().to_owned() };
            declarations.push_str(&format!(" {key}=\"{}\"", quick_xml::escape::escape(&value)));
        }
        declarations.push_str(" />\n");
    }
    let changed_descriptor = descriptor.replacen("</Images>", &format!("{declarations}</Images>"), 1);
    let png_path = stage.join("app/src/main/assets/cardtex_hd.png");
    fs::create_dir_all(png_path.parent().unwrap()).unwrap();
    restored.save(&png_path).unwrap();
    let decoded = image::open(&png_path).unwrap().to_rgba8();
    assert_eq!(decoded.view(0,0,current.width(),current.height()).to_image(),current);
    for name in &names {
        let entry = &archived["entries"][name];
        let (x,y) = positions[name];
        let pixels = decoded.view(x,y,number(entry,"w"),number(entry,"h")).to_image();
        assert_eq!(hash(pixels.as_raw()),entry["pixelsSha256"].as_str().unwrap());
    }
    write(&stage.join("app/src/main/assets/cardtex_hd.xml"),changed_descriptor.as_bytes());
    let files = ["app/src/main/assets/cardtex_hd.xml", "app/src/main/assets/cardtex_hd.png"].iter().map(|name| {
        json!({"path":name,"beforeSha256":hash(&fs::read(original.join(name)).unwrap()),"afterSha256":hash(&fs::read(stage.join(name)).unwrap())})
    }).collect::<Vec<_>>();
    write(&output.join("upgrade-plan.json"), &serde_json::to_vec_pretty(&json!({"target":original,"source":stage,"files":files})).unwrap());
    write(&output.join("pixel-verification.json"), &serde_json::to_vec_pretty(&json!({
        "originalSize":[current.width(),current.height()],"resultSize":[decoded.width(),decoded.height()],
        "source":archived["archive"],"originalPixelsIdentical":true,"originalDeclarationsIdentical":true,
        "restoredSprites":names,"uniqueNewRectangles":unique.len(),"independentDecode":true
    })).unwrap());
    println!("Verified {} recovered sprites; atlas {}x{}; originals preserved",names.len(),decoded.width(),decoded.height());
}
