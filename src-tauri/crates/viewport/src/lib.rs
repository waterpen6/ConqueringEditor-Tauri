use std::collections::{BTreeMap, BTreeSet};
mod flag_regions;

use domain::{
    CanonicalArea, CanonicalAreaType, CanonicalBoundaryPlacement, CanonicalLabel, CanonicalMap,
    CanonicalTerrain, CanonicalTextAlign, CanonicalRect, CommandError, DirtyChunk, RasterCellChange,
    ViewportQuery,
};

const MAGIC: &[u8; 4] = b"CEVP";
const VERSION: u16 = 6;
const HEADER_BYTES: u16 = 80;
pub const CHUNK_WORLD_SIZE: u32 = 512;
const MIN_ZOOM: f64 = 0.001;
const MAX_ZOOM: f64 = 64.0;
const MAX_PATCH_CELLS: usize = 8_388_608;
const MAX_PATCH_BYTES: usize = 64 * 1024 * 1024;

const LAYER_AREAS: u32 = 1 << 0;
const LAYER_BOUNDARIES: u32 = 1 << 1;
const LAYER_ANCHORS: u32 = 1 << 2;
const LAYER_LABELS: u32 = 1 << 3;

struct EncodedChunk {
    chunk_x: i32,
    chunk_y: i32,
    world_x: u32,
    world_y: u32,
    world_width: u16,
    world_height: u16,
    cell_width: u16,
    cell_height: u16,
    version: u64,
    area_ids: Vec<i16>,
}

struct PreparedArea {
    area: CanonicalArea,
    adjacency_count: usize,
    flag_regions: Vec<CanonicalRect>,
}

pub struct PreparedViewportPatch {
    operation_id: String,
    flags: u32,
    revision: u64,
    map_id: u32,
    map_width: u32,
    map_height: u32,
    grid_size: u8,
    clip: Option<(u32, u32, u32, u32)>,
    areas: Vec<PreparedArea>,
    chunks: Vec<EncodedChunk>,
    labels: Vec<CanonicalLabel>,
    total_cell_count: usize,
}

#[derive(Debug, Clone)]
struct SpatialChunk {
    world_x: u32,
    world_y: u32,
    world_width: u16,
    world_height: u16,
    cell_width: u16,
    cell_height: u16,
    source_x: u32,
    source_y: u32,
    version: u64,
}

#[derive(Debug, Clone)]
pub struct ViewportIndex {
    map_id: u32,
    map_width: u32,
    map_height: u32,
    grid_size: u8,
    cell_count: usize,
    label_count: usize,
    chunks: BTreeMap<(u32, u32), SpatialChunk>,
    area_chunks: BTreeMap<u32, BTreeSet<(u32, u32)>>,
    area_cell_counts: BTreeMap<u32, u32>,
    label_chunks: BTreeMap<(u32, u32), Vec<usize>>,
    flag_regions: flag_regions::Cache,
}

#[derive(Debug)]
pub struct ChunkVersionUpdate {
    map_id: u32,
    version: u64,
    chunk_keys: Vec<(u32, u32)>,
}

#[derive(Debug)]
pub struct RasterIndexUpdate {
    version_update: ChunkVersionUpdate,
    chunk_memberships: BTreeMap<(u32, u32), BTreeSet<u32>>,
    area_count_deltas: BTreeMap<u32, i64>,
}

impl ViewportIndex {
    pub fn build(map: &CanonicalMap, initial_version: u64) -> Result<Self, CommandError> {
        let (grid_width, grid_height, cell_count) = validate_map_geometry(map)?;
        let grid_size = u32::from(map.grid_size);
        let chunk_columns = map.width.div_ceil(CHUNK_WORLD_SIZE);
        let chunk_rows = map.height.div_ceil(CHUNK_WORLD_SIZE);
        let mut chunks = BTreeMap::new();

        for chunk_y in 0..chunk_rows {
            for chunk_x in 0..chunk_columns {
                let world_x = chunk_x * CHUNK_WORLD_SIZE;
                let world_y = chunk_y * CHUNK_WORLD_SIZE;
                let world_width = CHUNK_WORLD_SIZE.min(map.width - world_x);
                let world_height = CHUNK_WORLD_SIZE.min(map.height - world_y);
                chunks.insert(
                    (chunk_x, chunk_y),
                    SpatialChunk {
                        world_x,
                        world_y,
                        world_width: world_width as u16,
                        world_height: world_height as u16,
                        cell_width: (world_width / grid_size) as u16,
                        cell_height: (world_height / grid_size) as u16,
                        source_x: world_x / grid_size,
                        source_y: world_y / grid_size,
                        version: initial_version,
                    },
                );
            }
        }

        let mut area_chunk_sets = map
            .areas
            .keys()
            .copied()
            .map(|area_id| (area_id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        let mut counts = vec![0u32; i16::MAX as usize + 1];
        let chunk_cells = (CHUNK_WORLD_SIZE / grid_size) as usize;
        for (row_index, row) in map.area_ids.chunks_exact(grid_width as usize).enumerate() {
            for (chunk_x, cells) in row.chunks(chunk_cells).enumerate() {
                let key = (chunk_x as u32, row_index as u32 / chunk_cells as u32);
                let mut start = 0;
                while start < cells.len() {
                    let area_id = cells[start];
                    let mut end = start + 1;
                    while end < cells.len() && cells[end] == area_id { end += 1; }
                    if area_id != -1 {
                        let id = u32::try_from(area_id).map_err(|_| {
                            invalid_viewport_data(format!("规范地图网格包含非法地块 ID {area_id}"))
                        })?;
                        let memberships = area_chunk_sets.get_mut(&id).ok_or_else(|| {
                            invalid_viewport_data(format!("规范地图网格引用了不存在的地块 {id}"))
                        })?;
                        memberships.insert(key);
                        counts[id as usize] = counts[id as usize].checked_add((end - start) as u32)
                            .ok_or_else(|| invalid_viewport_data("地块单元计数超出 u32 范围"))?;
                    }
                    start = end;
                }
            }
        }
        let area_cell_counts = map.areas.keys().map(|&id| {
            (id, counts.get(id as usize).copied().unwrap_or(0))
        }).collect();
        let mut label_chunks = BTreeMap::<(u32, u32), Vec<usize>>::new();
        for (index, label) in map.labels.iter().enumerate() {
            if !label.visible {
                continue;
            }
            if !label.position.x.is_finite() || !label.position.y.is_finite() {
                return Err(invalid_viewport_data(format!(
                    "可见标签 {} 的位置不是有限数",
                    label.id
                )));
            }
            if label.position.x < 0.0
                || label.position.y < 0.0
                || label.position.x >= f64::from(map.width)
                || label.position.y >= f64::from(map.height)
            {
                continue;
            }
            let chunk_x = label.position.x.floor() as u32 / CHUNK_WORLD_SIZE;
            let chunk_y = label.position.y.floor() as u32 / CHUNK_WORLD_SIZE;
            label_chunks
                .entry((chunk_x, chunk_y))
                .or_default()
                .push(index);
        }

        debug_assert_eq!(map.area_ids.len(), cell_count);
        debug_assert_eq!(grid_height, map.height / grid_size);
        Ok(Self {
            map_id: map.map_id,
            map_width: map.width,
            map_height: map.height,
            grid_size: map.grid_size,
            cell_count,
            label_count: map.labels.len(),
            chunks,
            area_chunks: area_chunk_sets,
            area_cell_counts,
            label_chunks,
            flag_regions: flag_regions::Cache::default(),
        })
    }

    pub fn warm_display_regions(&self, map: &CanonicalMap) -> Result<(), CommandError> {
        validate_map_geometry(map)?;
        self.validate_map(map)?;
        if map.areas.len() > 8192 { return Ok(()); }
        let areas = map.areas.values().filter(|area|
            self.area_cell_counts.get(&area.id).copied().unwrap_or(0) > 0).collect::<Vec<_>>();
        if areas.is_empty() { return Ok(()); }
        let workers = std::thread::available_parallelism().map(|count| count.get().min(4)).unwrap_or(1);
        std::thread::scope(|scope| {
            let tasks = areas.chunks(areas.len().div_ceil(workers)).map(|chunk|
                scope.spawn(move || { for area in chunk { self.flag_regions.get(map, area); } })
            ).collect::<Vec<_>>();
            for task in tasks {
                task.join().map_err(|_| invalid_viewport_data("地块显示区域计算线程异常终止"))?;
            }
            Ok(())
        })
    }

    pub fn area_cell_count(&self, area_id: u32) -> Result<u32, CommandError> {
        self.area_cell_counts
            .get(&area_id)
            .copied()
            .ok_or_else(|| invalid_viewport_data(format!("空间索引不包含地块 {area_id}")))
    }

    pub fn dirty_chunks_for_area(&self, area_id: u32) -> Result<Vec<DirtyChunk>, CommandError> {
        let chunks = self.area_chunks.get(&area_id).ok_or_else(|| {
            CommandError::new(
                "INVALID_VIEWPORT_DATA",
                format!("空间索引不包含地块 {area_id}"),
                false,
            )
        })?;
        Ok(chunks
            .iter()
            .map(|&(chunk_x, chunk_y)| DirtyChunk {
                map_id: self.map_id,
                chunk_x: chunk_x as i32,
                chunk_y: chunk_y as i32,
            })
            .collect())
    }

    pub fn prepare_chunk_version_update(
        &self,
        dirty_chunks: &[DirtyChunk],
        version: u64,
    ) -> Result<ChunkVersionUpdate, CommandError> {
        let mut chunk_keys = Vec::with_capacity(dirty_chunks.len());
        let mut seen = BTreeSet::new();
        for dirty in dirty_chunks {
            if dirty.map_id != self.map_id || dirty.chunk_x < 0 || dirty.chunk_y < 0 {
                return Err(invalid_viewport_data("脏分块身份与当前地图空间索引不一致"));
            }
            let key = (dirty.chunk_x as u32, dirty.chunk_y as u32);
            if !seen.insert(key) {
                return Err(invalid_viewport_data("脏分块列表包含重复坐标"));
            }
            let chunk = self
                .chunks
                .get(&key)
                .ok_or_else(|| invalid_viewport_data("脏分块坐标超出地图空间索引"))?;
            if version <= chunk.version {
                return Err(CommandError::new(
                    "INVALID_VIEWPORT_VERSION",
                    format!(
                        "分块 ({}, {}) 的新版本 {version} 必须大于当前 {}",
                        key.0, key.1, chunk.version
                    ),
                    false,
                ));
            }
            chunk_keys.push(key);
        }
        Ok(ChunkVersionUpdate {
            map_id: self.map_id,
            version,
            chunk_keys,
        })
    }

    pub fn commit_chunk_version_update(&mut self, update: ChunkVersionUpdate) {
        debug_assert_eq!(self.map_id, update.map_id);
        self.flag_regions.clear();
        for key in update.chunk_keys {
            let chunk = self
                .chunks
                .get_mut(&key)
                .expect("经过预检的分块版本更新必须仍存在");
            debug_assert!(update.version > chunk.version);
            chunk.version = update.version;
        }
    }

    pub fn dirty_chunks_for_cell_indices(
        &self,
        cell_indices: &[u32],
    ) -> Result<Vec<DirtyChunk>, CommandError> {
        let grid_width = self.map_width / u32::from(self.grid_size);
        let mut chunk_keys = BTreeSet::new();
        let mut previous = None;
        for &index in cell_indices {
            if previous.is_some_and(|value| value >= index) {
                return Err(invalid_viewport_data("栅格单元索引必须严格递增且不重复"));
            }
            previous = Some(index);
            let index = usize::try_from(index)
                .map_err(|_| invalid_viewport_data("栅格单元索引超出 usize 范围"))?;
            if index >= self.cell_count {
                return Err(invalid_viewport_data("栅格单元索引超出地图范围"));
            }
            let grid_x = index as u32 % grid_width;
            let grid_y = index as u32 / grid_width;
            chunk_keys.insert((
                grid_x * u32::from(self.grid_size) / CHUNK_WORLD_SIZE,
                grid_y * u32::from(self.grid_size) / CHUNK_WORLD_SIZE,
            ));
        }
        Ok(chunk_keys
            .into_iter()
            .map(|(chunk_x, chunk_y)| DirtyChunk {
                map_id: self.map_id,
                chunk_x: chunk_x as i32,
                chunk_y: chunk_y as i32,
            })
            .collect())
    }

    pub fn prepare_raster_update(
        &self,
        map: &CanonicalMap,
        changes: &[RasterCellChange],
        version: u64,
    ) -> Result<RasterIndexUpdate, CommandError> {
        self.validate_map(map)?;
        if changes.is_empty() {
            return Err(invalid_viewport_data("栅格索引更新不能为空"));
        }
        let mut previous = None;
        let mut deltas = BTreeMap::<u32, i64>::new();
        let mut indices = Vec::with_capacity(changes.len());
        for change in changes {
            if previous.is_some_and(|value| value >= change.index) {
                return Err(invalid_viewport_data("栅格变更必须按索引严格递增且不重复"));
            }
            previous = Some(change.index);
            let index = usize::try_from(change.index)
                .map_err(|_| invalid_viewport_data("栅格单元索引超出 usize 范围"))?;
            if map.area_ids.get(index) != Some(&change.after) || change.before == change.after {
                return Err(invalid_viewport_data("栅格变更与候选规范地图不一致"));
            }
            if change.before >= 0 {
                let area_id = change.before as u32;
                if !self.area_cell_counts.contains_key(&area_id) {
                    return Err(invalid_viewport_data(format!(
                        "栅格变更引用了不存在的来源地块 {area_id}"
                    )));
                }
                *deltas.entry(area_id).or_default() -= 1;
            }
            if change.after >= 0 {
                let area_id = change.after as u32;
                if !self.area_cell_counts.contains_key(&area_id) {
                    return Err(invalid_viewport_data(format!(
                        "栅格变更引用了不存在的目标地块 {area_id}"
                    )));
                }
                *deltas.entry(area_id).or_default() += 1;
            }
            indices.push(change.index);
        }
        for (&area_id, &delta) in &deltas {
            let next = i64::from(self.area_cell_counts[&area_id]) + delta;
            if next <= 0 || next > i64::from(u32::MAX) {
                return Err(invalid_viewport_data(format!(
                    "栅格变更会让地块 {area_id} 失去全部单元或计数溢出"
                )));
            }
        }

        let dirty_chunks = self.dirty_chunks_for_cell_indices(&indices)?;
        let version_update = self.prepare_chunk_version_update(&dirty_chunks, version)?;
        let mut chunk_memberships = BTreeMap::new();
        for key in &version_update.chunk_keys {
            chunk_memberships.insert(*key, self.area_ids_in_chunk(map, *key)?);
        }
        Ok(RasterIndexUpdate {
            version_update,
            chunk_memberships,
            area_count_deltas: deltas,
        })
    }

    pub fn commit_raster_update(&mut self, update: RasterIndexUpdate) {
        debug_assert_eq!(self.map_id, update.version_update.map_id);
        for (&key, area_ids) in &update.chunk_memberships {
            for chunks in self.area_chunks.values_mut() {
                chunks.remove(&key);
            }
            for area_id in area_ids {
                self.area_chunks
                    .get_mut(area_id)
                    .expect("经过预检的栅格分块只引用规范地块")
                    .insert(key);
            }
        }
        for (area_id, delta) in update.area_count_deltas {
            let count = self
                .area_cell_counts
                .get_mut(&area_id)
                .expect("经过预检的栅格计数只引用规范地块");
            *count = (i64::from(*count) + delta) as u32;
        }
        self.commit_chunk_version_update(update.version_update);
    }

    fn area_ids_in_chunk(
        &self,
        map: &CanonicalMap,
        key: (u32, u32),
    ) -> Result<BTreeSet<u32>, CommandError> {
        let chunk = self
            .chunks
            .get(&key)
            .ok_or_else(|| invalid_viewport_data("栅格更新引用了不存在的空间分块"))?;
        let grid_width = self.map_width / u32::from(self.grid_size);
        let mut area_ids = BTreeSet::new();
        for row in 0..u32::from(chunk.cell_height) {
            let offset = ((chunk.source_y + row) * grid_width + chunk.source_x) as usize;
            let end = offset + usize::from(chunk.cell_width);
            let source = map
                .area_ids
                .get(offset..end)
                .ok_or_else(|| invalid_viewport_data("栅格更新读取空间分块时越界"))?;
            for &area_id in source {
                if area_id < 0 {
                    continue;
                }
                let area_id = area_id as u32;
                if !map.areas.contains_key(&area_id) {
                    return Err(invalid_viewport_data(format!(
                        "栅格更新引用了不存在的地块 {area_id}"
                    )));
                }
                area_ids.insert(area_id);
            }
        }
        Ok(area_ids)
    }

    fn validate_map(&self, map: &CanonicalMap) -> Result<(), CommandError> {
        if self.map_id != map.map_id
            || self.map_width != map.width
            || self.map_height != map.height
            || self.grid_size != map.grid_size
            || self.cell_count != map.area_ids.len()
            || self.label_count != map.labels.len()
        {
            return Err(invalid_viewport_data(
                "规范地图与已构建的视口空间索引不一致",
            ));
        }
        Ok(())
    }
}

pub fn encode_viewport_patch(
    map: &CanonicalMap,
    index: &ViewportIndex,
    query: &ViewportQuery,
    current_revision: u64,
) -> Result<Vec<u8>, CommandError> {
    prepare_viewport_patch(map, index, query, current_revision)?.encode()
}

pub fn prepare_viewport_patch(
    map: &CanonicalMap,
    index: &ViewportIndex,
    query: &ViewportQuery,
    current_revision: u64,
) -> Result<PreparedViewportPatch, CommandError> {
    validate_query(map, index, query, current_revision)?;
    let flags = layer_flags(&query.layers)?;
    let clip = clipped_bounds(map, query);
    
    let total_cell_count = if let Some((left, top, right, bottom)) = clip {
        let grid = u64::from(map.grid_size);
        let aligned_right = (u64::from(right).div_ceil(u64::from(CHUNK_WORLD_SIZE))
            * u64::from(CHUNK_WORLD_SIZE)).min(u64::from(map.width));
        let aligned_bottom = (u64::from(bottom).div_ceil(u64::from(CHUNK_WORLD_SIZE))
            * u64::from(CHUNK_WORLD_SIZE)).min(u64::from(map.height));
        let columns = (aligned_right - u64::from(left / CHUNK_WORLD_SIZE * CHUNK_WORLD_SIZE)) / grid;
        let rows = (aligned_bottom - u64::from(top / CHUNK_WORLD_SIZE * CHUNK_WORLD_SIZE)) / grid;
        usize::try_from(columns * rows)
            .map_err(|_| viewport_too_large("视口地块网格数量计算溢出"))?
    } else { 0 };
    if total_cell_count > MAX_PATCH_CELLS {
        return Err(viewport_too_large(format!(
            "视口包含 {total_cell_count} 个网格，超过单次 {MAX_PATCH_CELLS} 个网格的上限"
        )));
    }

    let chunks = encode_chunks(map, index, clip)?;
    let mut visible_area_ids = vec![false; i16::MAX as usize + 1];
    for chunk in &chunks {
        for &id in &chunk.area_ids {
            if id >= 0 { visible_area_ids[id as usize] = true; }
        }
    }
    let labels = if flags & LAYER_LABELS != 0 {
        visible_labels(map, index, clip)?
            .into_iter()
            .cloned()
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let visible_areas = visible_area_ids
        .iter().enumerate()
        .filter(|(_, visible)| **visible)
        .map(|(area_id, _)| {
            let area_id = area_id as u32;
            let area = map.areas.get(&area_id).ok_or_else(|| {
                CommandError::new(
                    "INVALID_VIEWPORT_DATA",
                    format!("地块网格引用了不存在的地块 {area_id}"),
                    false,
                )
            })?;
            Ok(area)
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let prepare_area = |area: &CanonicalArea| PreparedArea {
        area: area.clone(),
        adjacency_count: map.adjacency.get(&area.id).map_or(0, Vec::len),
        flag_regions: index.flag_regions.get(map, area),
    };
    let workers = std::thread::available_parallelism().map(|count| count.get().min(4)).unwrap_or(1);
    let areas = if visible_areas.len() >= 256 && workers > 1 {
        std::thread::scope(|scope| {
            let tasks = visible_areas.chunks(visible_areas.len().div_ceil(workers))
                .map(|chunk| scope.spawn(move || chunk.iter().map(|area| prepare_area(area)).collect::<Vec<_>>()))
                .collect::<Vec<_>>();
            let mut areas = Vec::with_capacity(visible_areas.len());
            for task in tasks {
                areas.extend(task.join().map_err(|_| invalid_viewport_data("地块显示区域计算线程异常终止"))?);
            }
            Ok::<_, CommandError>(areas)
        })?
    } else {
        visible_areas.iter().map(|area| prepare_area(area)).collect()
    };

    Ok(PreparedViewportPatch {
        operation_id: query.operation_id.clone(),
        flags,
        revision: current_revision,
        map_id: map.map_id,
        map_width: map.width,
        map_height: map.height,
        grid_size: map.grid_size,
        clip,
        areas,
        chunks,
        labels,
        total_cell_count,
    })
}

pub fn prepare_map_object_layout(
    map: &CanonicalMap, index: &ViewportIndex, query: &ViewportQuery, current_revision: u64,
) -> Result<PreparedViewportPatch, CommandError> {
    validate_query(map, index, query, current_revision)?;
    
    
    let areas = map.areas.values()
        .filter(|area| index.area_cell_counts.get(&area.id).copied().unwrap_or(0) > 0)
        .map(|area| PreparedArea { area: area.clone(),
            adjacency_count: map.adjacency.get(&area.id).map_or(0, Vec::len),
            flag_regions: index.flag_regions.get(map, area) }).collect();
    Ok(PreparedViewportPatch {
        operation_id: query.operation_id.clone(), flags: LAYER_ANCHORS, revision: current_revision,
        map_id: map.map_id, map_width: map.width, map_height: map.height, grid_size: map.grid_size,
        clip: Some((0, 0, map.width, map.height)), areas, chunks: Vec::new(), labels: Vec::new(), total_cell_count: 0,
    })
}

impl PreparedViewportPatch {
    pub fn encode(self) -> Result<Vec<u8>, CommandError> {
        let operation_id = self.operation_id.as_bytes();
        let operation_id_length = u16::try_from(operation_id.len())
            .map_err(|_| invalid_viewport("操作 ID 超出二进制协议上限"))?;
        let payload_length = self.encoded_payload_length(operation_id.len())?;
        if payload_length > MAX_PATCH_BYTES {
            return Err(viewport_too_large(format!(
                "视口补丁负载 {} 字节，超过 {} 字节上限",
                payload_length,
                MAX_PATCH_BYTES
            )));
        }
        let payload_length_u32 = u32::try_from(payload_length)
            .map_err(|_| viewport_too_large("视口补丁长度超出 u32 表达范围"))?;
        let palette_count = u32::try_from(self.areas.len())
            .map_err(|_| viewport_too_large("可见地块数量超出 u32 表达范围"))?;
        let chunk_count = u32::try_from(self.chunks.len())
            .map_err(|_| viewport_too_large("可见分块数量超出 u32 表达范围"))?;
        let label_count = u32::try_from(self.labels.len())
            .map_err(|_| viewport_too_large("可见标签数量超出 u32 表达范围"))?;
        let total_cell_count = u32::try_from(self.total_cell_count)
            .map_err(|_| viewport_too_large("视口网格数量超出 u32 表达范围"))?;
        let (clip_left, clip_top, clip_right, clip_bottom) =
            self.clip.unwrap_or((0, 0, 0, 0));

        let total_length = usize::from(HEADER_BYTES)
            .checked_add(payload_length)
            .ok_or_else(|| viewport_too_large("视口补丁总长度计算溢出"))?;
        let mut bytes = Vec::with_capacity(total_length);
        bytes.extend_from_slice(MAGIC);
        push_u16(&mut bytes, VERSION);
        push_u16(&mut bytes, HEADER_BYTES);
        push_u32(&mut bytes, self.flags);
        push_u32(&mut bytes, 0);
        push_u64(&mut bytes, self.revision);
        push_u32(&mut bytes, self.map_id);
        push_u32(&mut bytes, self.map_width);
        push_u32(&mut bytes, self.map_height);
        push_u16(&mut bytes, CHUNK_WORLD_SIZE as u16);
        push_u16(&mut bytes, u16::from(self.grid_size));
        push_u32(&mut bytes, clip_left);
        push_u32(&mut bytes, clip_top);
        push_u32(&mut bytes, clip_right);
        push_u32(&mut bytes, clip_bottom);
        push_u32(&mut bytes, palette_count);
        push_u32(&mut bytes, chunk_count);
        push_u32(&mut bytes, label_count);
        push_u32(&mut bytes, total_cell_count);
        push_u16(&mut bytes, operation_id_length);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, payload_length_u32);
        debug_assert_eq!(bytes.len(), usize::from(HEADER_BYTES));
        bytes.extend_from_slice(operation_id);
        for prepared in &self.areas {
            encode_area(
                &mut bytes,
                &prepared.area,
                prepared.adjacency_count,
                &prepared.flag_regions,
            )?;
        }
        for chunk in &self.chunks {
            encode_chunk(&mut bytes, chunk)?;
        }
        for label in &self.labels {
            encode_label(&mut bytes, label)?;
        }
        if bytes.len() != total_length {
            return Err(CommandError::internal("视口补丁预计算长度与编码结果不一致"));
        }
        Ok(bytes)
    }

    fn encoded_payload_length(&self, operation_id_length: usize) -> Result<usize, CommandError> {
        const AREA_FIXED_BYTES: usize = 74;
        const CHUNK_FIXED_BYTES: usize = 40;
        const LABEL_FIXED_BYTES: usize = 64;

        let mut length = operation_id_length;
        for prepared in &self.areas {
            length = checked_payload_length(length, AREA_FIXED_BYTES)?;
            length = checked_payload_length(length, prepared.area.name.len())?;
            length = checked_payload_length(length, prepared.flag_regions.len() * 16)?;
        }
        for chunk in &self.chunks {
            length = checked_payload_length(length, CHUNK_FIXED_BYTES)?;
            length = checked_payload_length(
                length,
                chunk
                    .area_ids
                    .len()
                    .checked_mul(2)
                    .ok_or_else(|| viewport_too_large("分块负载长度计算溢出"))?,
            )?;
        }
        for label in &self.labels {
            length = checked_payload_length(length, LABEL_FIXED_BYTES)?;
            length = checked_payload_length(length, label.id.len())?;
            length = checked_payload_length(length, label.text.len())?;
            length = checked_payload_length(length, label.font_family.len())?;
        }
        Ok(length)
    }
}

fn checked_payload_length(current: usize, additional: usize) -> Result<usize, CommandError> {
    current
        .checked_add(additional)
        .ok_or_else(|| viewport_too_large("视口补丁负载长度计算溢出"))
}

fn validate_query(
    map: &CanonicalMap,
    index: &ViewportIndex,
    query: &ViewportQuery,
    current_revision: u64,
) -> Result<(), CommandError> {
    if query.revision != current_revision {
        return Err(CommandError::new(
            "REVISION_CONFLICT",
            format!(
                "视口查询 revision {} 已过期，当前为 {}",
                query.revision, current_revision
            ),
            true,
        ));
    }
    if !valid_operation_id(&query.operation_id) {
        return Err(
            invalid_viewport("操作 ID 必须为 1 到 72 位 ASCII 字母、数字、连字符或下划线")
                .field("operationId"),
        );
    }
    if query.import_id.is_empty() || query.import_id != query.import_id.trim() {
        return Err(invalid_viewport("导入工作副本 ID 不能为空或包含首尾空白").field("importId"));
    }
    if query.map_id != map.map_id {
        return Err(CommandError::new(
            "UNKNOWN_MAP",
            format!(
                "请求地图 {} 与已选择地图 {} 不一致",
                query.map_id, map.map_id
            ),
            false,
        )
        .field("mapId"));
    }
    if !query.left.is_finite()
        || !query.top.is_finite()
        || !query.right.is_finite()
        || !query.bottom.is_finite()
        || query.left >= query.right
        || query.top >= query.bottom
    {
        return Err(invalid_viewport("视口边界必须是递增的有限世界坐标"));
    }
    if !query.zoom.is_finite() || !(MIN_ZOOM..=MAX_ZOOM).contains(&query.zoom) {
        return Err(
            invalid_viewport(format!("缩放比例必须位于 {MIN_ZOOM} 到 {MAX_ZOOM} 之间"))
                .field("zoom"),
        );
    }
    validate_map_geometry(map)?;
    index.validate_map(map)?;
    Ok(())
}

fn validate_map_geometry(map: &CanonicalMap) -> Result<(u32, u32, usize), CommandError> {
    let grid_size = u32::from(map.grid_size);
    if map.width == 0
        || map.height == 0
        || !matches!(map.grid_size, 4 | 8)
        || !map.width.is_multiple_of(grid_size)
        || !map.height.is_multiple_of(grid_size)
    {
        return Err(CommandError::new(
            "INVALID_VIEWPORT_DATA",
            "地图尺寸不能按声明的 4/8 网格无损切分",
            false,
        ));
    }
    let grid_width = map.width / grid_size;
    let grid_height = map.height / grid_size;
    let expected_cells = usize::try_from(grid_width)
        .ok()
        .and_then(|width| {
            usize::try_from(grid_height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| viewport_too_large("地图网格数量计算溢出"))?;
    if map.area_ids.len() != expected_cells {
        return Err(CommandError::new(
            "INVALID_VIEWPORT_DATA",
            "规范地图的地块网格长度与宽高不一致",
            false,
        ));
    }
    Ok((grid_width, grid_height, expected_cells))
}

fn valid_operation_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 72
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn layer_flags(layers: &[String]) -> Result<u32, CommandError> {
    if layers.is_empty() {
        return Err(invalid_viewport("视口查询至少需要一个图层").field("layers"));
    }
    let mut flags = 0u32;
    let mut seen = BTreeSet::new();
    for layer in layers {
        if !seen.insert(layer.as_str()) {
            return Err(invalid_viewport(format!("视口图层 {layer} 重复声明")).field("layers"));
        }
        flags |= match layer.as_str() {
            "areas" => LAYER_AREAS,
            "boundaries" => LAYER_BOUNDARIES,
            "anchors" => LAYER_ANCHORS,
            "labels" => LAYER_LABELS,
            _ => {
                return Err(invalid_viewport(format!("不支持的视口图层 {layer}")).field("layers"));
            }
        };
    }
    Ok(flags)
}

fn clipped_bounds(map: &CanonicalMap, query: &ViewportQuery) -> Option<(u32, u32, u32, u32)> {
    if query.right <= 0.0
        || query.bottom <= 0.0
        || query.left >= f64::from(map.width)
        || query.top >= f64::from(map.height)
    {
        return None;
    }
    let left = query.left.max(0.0).floor() as u32;
    let top = query.top.max(0.0).floor() as u32;
    let right = query.right.min(f64::from(map.width)).ceil() as u32;
    let bottom = query.bottom.min(f64::from(map.height)).ceil() as u32;
    (left < right && top < bottom).then_some((left, top, right, bottom))
}

fn encode_chunks(
    map: &CanonicalMap,
    index: &ViewportIndex,
    clip: Option<(u32, u32, u32, u32)>,
) -> Result<Vec<EncodedChunk>, CommandError> {
    let Some((left, top, right, bottom)) = clip else {
        return Ok(Vec::new());
    };
    let grid_size = u32::from(map.grid_size);
    let grid_width = map.width / grid_size;
    let start_chunk_x = left / CHUNK_WORLD_SIZE;
    let start_chunk_y = top / CHUNK_WORLD_SIZE;
    let end_chunk_x = (right - 1) / CHUNK_WORLD_SIZE;
    let end_chunk_y = (bottom - 1) / CHUNK_WORLD_SIZE;
    let mut chunks = Vec::new();

    for chunk_y in start_chunk_y..=end_chunk_y {
        for chunk_x in start_chunk_x..=end_chunk_x {
            let indexed = index
                .chunks
                .get(&(chunk_x, chunk_y))
                .ok_or_else(|| invalid_viewport_data("裁剪范围引用了不存在的空间分块"))?;
            let cell_width = u32::from(indexed.cell_width);
            let cell_height = u32::from(indexed.cell_height);
            let mut area_ids = Vec::with_capacity((cell_width * cell_height) as usize);
            for row in 0..cell_height {
                let offset = ((indexed.source_y + row) * grid_width + indexed.source_x) as usize;
                let end = offset + usize::from(indexed.cell_width);
                let source = map.area_ids.get(offset..end).ok_or_else(|| {
                    CommandError::new(
                        "INVALID_VIEWPORT_DATA",
                        "规范地图网格在分块读取时越界",
                        false,
                    )
                })?;
                area_ids.extend_from_slice(source);
            }
            chunks.push(EncodedChunk {
                chunk_x: i32::try_from(chunk_x)
                    .map_err(|_| viewport_too_large("分块 X 坐标超出 i32 范围"))?,
                chunk_y: i32::try_from(chunk_y)
                    .map_err(|_| viewport_too_large("分块 Y 坐标超出 i32 范围"))?,
                world_x: indexed.world_x,
                world_y: indexed.world_y,
                world_width: indexed.world_width,
                world_height: indexed.world_height,
                cell_width: indexed.cell_width,
                cell_height: indexed.cell_height,
                version: indexed.version,
                area_ids,
            });
        }
    }
    Ok(chunks)
}

fn visible_labels<'a>(
    map: &'a CanonicalMap,
    index: &ViewportIndex,
    clip: Option<(u32, u32, u32, u32)>,
) -> Result<Vec<&'a CanonicalLabel>, CommandError> {
    let Some((left, top, right, bottom)) = clip else {
        return Ok(Vec::new());
    };
    let start_chunk_x = left / CHUNK_WORLD_SIZE;
    let start_chunk_y = top / CHUNK_WORLD_SIZE;
    let end_chunk_x = (right - 1) / CHUNK_WORLD_SIZE;
    let end_chunk_y = (bottom - 1) / CHUNK_WORLD_SIZE;
    let mut candidate_indices = BTreeSet::new();
    for chunk_y in start_chunk_y..=end_chunk_y {
        for chunk_x in start_chunk_x..=end_chunk_x {
            if let Some(indices) = index.label_chunks.get(&(chunk_x, chunk_y)) {
                candidate_indices.extend(indices.iter().copied());
            }
        }
    }
    let mut labels = Vec::new();
    for label_index in candidate_indices {
        let label = map
            .labels
            .get(label_index)
            .ok_or_else(|| invalid_viewport_data("标签空间索引引用了不存在的规范标签"))?;
        if label.visible
            && label.position.x >= f64::from(left)
            && label.position.y >= f64::from(top)
            && label.position.x < f64::from(right)
            && label.position.y < f64::from(bottom)
        {
            labels.push(label);
        }
    }
    Ok(labels)
}

fn encode_area(
    bytes: &mut Vec<u8>,
    area: &CanonicalArea,
    adjacency_count: usize,
    flag_regions: &[CanonicalRect],
) -> Result<(), CommandError> {
    let name = sized_utf8(&area.name, "地块名称")?;
    push_i32(
        bytes,
        i32::try_from(area.id)
            .map_err(|_| invalid_viewport_data(format!("地块 {} 超出 i32 范围", area.id)))?,
    );
    push_u32(bytes, parse_color(&area.color, "地块颜色")?);
    bytes.push(match area.terrain {
        CanonicalTerrain::Land => 0,
        CanonicalTerrain::Sea => 1,
    });
    bytes.push(match area.area_type {
        CanonicalAreaType::Normal => 0,
        CanonicalAreaType::Capital => 1,
        CanonicalAreaType::Port => 2,
        CanonicalAreaType::LargeCity => 3,
        CanonicalAreaType::NormalCity => 4,
    });
    let visual_flags = match area.visual_terrain {
        None => 0,
        Some(CanonicalTerrain::Land) => 2,
        Some(CanonicalTerrain::Sea) => 6,
    };
    push_u16(bytes, u16::from(area.uses_global_color) | visual_flags | ((area.movement_cost - 1) << 3) | (u16::from(area.unit_capacity - 1) << 10));
    push_i32(bytes, area.tax);
    push_i32(bytes, area.industry);
    push_i32(bytes, area.attack_bonus.map(i32::from).unwrap_or(i32::MIN));
    push_i32(bytes, area.defense_bonus.map(i32::from).unwrap_or(i32::MIN));
    for (value, label) in [
        (area.bounds.x, "地块边界 x"),
        (area.bounds.y, "地块边界 y"),
        (area.bounds.width, "地块边界宽度"),
        (area.bounds.height, "地块边界高度"),
        (area.anchors.army.x, "部队锚点 x"),
        (area.anchors.army.y, "部队锚点 y"),
        (area.anchors.construction.x, "建筑锚点 x"),
        (area.anchors.construction.y, "建筑锚点 y"),
        (area.anchors.installation.x, "设施锚点 x"),
        (area.anchors.installation.y, "设施锚点 y"),
    ] {
        push_f32(bytes, finite_f32(value, label)?);
    }
    push_u16(
        bytes,
        u16::try_from(adjacency_count)
            .map_err(|_| invalid_viewport_data("地块邻接数量超出 u16 范围"))?,
    );
    push_u16(bytes, name.len() as u16);
    bytes.extend_from_slice(name);
    push_u16(bytes, flag_regions.len() as u16);
    for rect in flag_regions {
        for value in [rect.x, rect.y, rect.width, rect.height] {
            push_f32(bytes, finite_f32(value, "旗帜安全区域")?);
        }
    }
    Ok(())
}

fn encode_chunk(bytes: &mut Vec<u8>, chunk: &EncodedChunk) -> Result<(), CommandError> {
    let byte_length = chunk
        .area_ids
        .len()
        .checked_mul(2)
        .and_then(|length| u32::try_from(length).ok())
        .ok_or_else(|| viewport_too_large("分块负载长度超出 u32 范围"))?;
    push_i32(bytes, chunk.chunk_x);
    push_i32(bytes, chunk.chunk_y);
    push_u32(bytes, chunk.world_x);
    push_u32(bytes, chunk.world_y);
    push_u16(bytes, chunk.world_width);
    push_u16(bytes, chunk.world_height);
    push_u16(bytes, chunk.cell_width);
    push_u16(bytes, chunk.cell_height);
    push_u64(bytes, chunk.version);
    push_u32(bytes, byte_length);
    push_u32(bytes, 0);
    for area_id in &chunk.area_ids {
        bytes.extend_from_slice(&area_id.to_le_bytes());
    }
    Ok(())
}

fn encode_label(bytes: &mut Vec<u8>, label: &CanonicalLabel) -> Result<(), CommandError> {
    let id = sized_utf8(&label.id, "标签 ID")?;
    let text = sized_utf8(&label.text, "标签文本")?;
    let font_family = sized_utf8(&label.font_family, "标签字体")?;
    for (value, field) in [
        (label.position.x, "标签 x"),
        (label.position.y, "标签 y"),
        (label.font_size, "标签字号"),
    ] {
        push_f32(bytes, finite_f32(value, field)?);
    }
    push_u32(bytes, parse_color(&label.color, "标签颜色")?);
    push_u32(bytes, parse_color(&label.stroke_color, "标签描边颜色")?);
    for (value, field) in [
        (label.stroke_width, "标签描边宽度"),
        (label.rotation, "标签旋转"),
        (label.scale_x, "标签横向缩放"),
        (label.scale_y, "标签纵向缩放"),
        (label.skew_x, "标签横向倾斜"),
        (label.skew_y, "标签纵向倾斜"),
        (label.bend, "标签弯曲"),
        (label.opacity, "标签不透明度"),
    ] {
        push_f32(bytes, finite_f32(value, field)?);
    }
    bytes.push(match label.align {
        CanonicalTextAlign::Left => 0,
        CanonicalTextAlign::Center => 1,
        CanonicalTextAlign::Right => 2,
    });
    bytes.push(match label.boundary_placement {
        CanonicalBoundaryPlacement::Above => 0,
        CanonicalBoundaryPlacement::Below => 1,
        CanonicalBoundaryPlacement::Inherit => 2,
    });
    push_u16(bytes, u16::from(label.visible));
    push_u16(bytes, id.len() as u16);
    push_u16(bytes, text.len() as u16);
    push_u16(bytes, font_family.len() as u16);
    push_u16(bytes, 0);
    bytes.extend_from_slice(id);
    bytes.extend_from_slice(text);
    bytes.extend_from_slice(font_family);
    Ok(())
}

fn sized_utf8<'a>(value: &'a str, label: &str) -> Result<&'a [u8], CommandError> {
    let bytes = value.as_bytes();
    u16::try_from(bytes.len())
        .map(|_| bytes)
        .map_err(|_| invalid_viewport_data(format!("{label} 的 UTF-8 长度超出 u16 范围")))
}

fn finite_f32(value: f64, label: &str) -> Result<f32, CommandError> {
    let value = value as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(invalid_viewport_data(format!("{label} 超出 f32 表达范围")))
    }
}

fn parse_color(value: &str, label: &str) -> Result<u32, CommandError> {
    let hex = value.strip_prefix('#').ok_or_else(|| {
        invalid_viewport_data(format!("{label} {value} 不是受支持的十六进制颜色"))
    })?;
    if !hex.is_ascii() {
        return Err(invalid_viewport_data(format!(
            "{label} {value} 包含非 ASCII 字符"
        )));
    }
    let (red, green, blue, alpha) = match hex.len() {
        3 | 4 => {
            let mut digits = hex.chars().map(|digit| digit.to_digit(16));
            let red = digits.next().flatten();
            let green = digits.next().flatten();
            let blue = digits.next().flatten();
            let alpha = if hex.len() == 4 {
                digits.next().flatten()
            } else {
                Some(15)
            };
            match (red, green, blue, alpha) {
                (Some(red), Some(green), Some(blue), Some(alpha)) => {
                    (red * 17, green * 17, blue * 17, alpha * 17)
                }
                _ => return Err(invalid_viewport_data(format!("{label} {value} 无效"))),
            }
        }
        6 | 8 => {
            let parse = |range: std::ops::Range<usize>| u32::from_str_radix(&hex[range], 16).ok();
            let alpha = if hex.len() == 8 {
                parse(6..8)
            } else {
                Some(255)
            };
            match (parse(0..2), parse(2..4), parse(4..6), alpha) {
                (Some(red), Some(green), Some(blue), Some(alpha)) => (red, green, blue, alpha),
                _ => return Err(invalid_viewport_data(format!("{label} {value} 无效"))),
            }
        }
        _ => {
            return Err(invalid_viewport_data(format!(
                "{label} {value} 必须使用 #RGB、#RGBA、#RRGGBB 或 #RRGGBBAA"
            )));
        }
    };
    Ok((red << 24) | (green << 16) | (blue << 8) | alpha)
}

fn invalid_viewport(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_VIEWPORT", message, false)
}

fn invalid_viewport_data(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_VIEWPORT_DATA", message, false)
}

fn viewport_too_large(message: impl Into<String>) -> CommandError {
    CommandError::new("VIEWPORT_TOO_LARGE", message, true)
}

fn push_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_i32(bytes: &mut Vec<u8>, value: i32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(bytes: &mut Vec<u8>, value: f32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod loading_tests;
