use super::{index_area_sprites, invalid, read_atlas_texture, AtlasPage, AtlasPageKey, AtlasPlacement};
use domain::{CanonicalMap, CommandError};
use image::{GenericImageView, RgbaImage, SubImage};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};



const RESIDENT_PAGES: usize = 4;

pub(super) struct AreaSpriteSource<'a> {
    root: &'a Path,
    pages: &'a BTreeMap<AtlasPageKey, AtlasPage>,
    locations: BTreeMap<u32, (AtlasPageKey, AtlasPlacement)>,
    textures: VecDeque<(AtlasPageKey, RgbaImage)>,
}

impl<'a> AreaSpriteSource<'a> {
    pub(super) fn placement(&self, area_id: u32) -> Result<AtlasPlacement, CommandError> {
        self.locations.get(&area_id).map(|(_, placement)| *placement)
            .ok_or_else(|| invalid(format!("原图集缺少地块 {area_id} 的像素")))
    }

    pub(super) fn new(
        root: &'a Path,
        pages: &'a BTreeMap<AtlasPageKey, AtlasPage>,
        map: &CanonicalMap,
    ) -> Result<Self, CommandError> {
        Ok(Self {
            root,
            pages,
            locations: index_area_sprites(pages, map)?,
            textures: VecDeque::new(),
        })
    }

    pub(super) fn get(&mut self, area_id: u32) -> Result<SubImage<&RgbaImage>, CommandError> {
        let (key, placement) = *self.locations.get(&area_id)
            .ok_or_else(|| invalid(format!("原图集缺少地块 {area_id} 的像素")))?;
        if let Some(index) = self.textures.iter().position(|(candidate, _)| *candidate == key) {
            if index + 1 != self.textures.len() {
                let entry = self.textures.remove(index).expect("resident page index exists");
                self.textures.push_back(entry);
            }
        } else {
            if self.textures.len() == RESIDENT_PAGES {
                self.textures.pop_front();
            }
            let texture = read_atlas_texture(self.root, &self.pages[&key])?;
            self.textures.push_back((key, texture));
        }
        let texture = &self.textures.back().expect("requested page is resident").1;
        Ok(texture.view(placement.x, placement.y, placement.width, placement.height))
    }
}
