use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Cache> buildingPlacements;"###],
        after: r###"std::vector<std::vector<Cache>> buildingPlacements;"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        PrepareFixedFlagPlacements(scene);"###],
        after: r###"        PrepareFixedFlagPlacements(scene);
        for (auto &caches : buildingPlacements) caches.clear();"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &cache = buildingPlacements[area->id];
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        for (const auto &region : areaRegions[area->id]) {
            const float fit = std::min(1.0f, std::min(region.w / gridWidth, region.h / gridHeight));
            if (!(fit > 0)) continue;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    if (count > 1) {
        float nearestDistance = std::numeric_limits<float>::max(), nearestX = x, nearestY = y;
        for (const auto &region : areaRegions[area->id]) {
            const float px = std::max(region.x, std::min(x, region.x + region.w));
            const float py = std::max(region.y, std::min(y, region.y + region.h));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (distance < nearestDistance) {
                nearestDistance = distance; nearestX = px; nearestY = py;
            }
        }
        x = nearestX; y = nearestY;
    }
    return true;
}"###,
r###"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &caches = buildingPlacements[area->id];
    auto cached = std::find_if(caches.begin(), caches.end(), [&](const Cache &entry) {
        return entry.preferredX == x && entry.preferredY == y &&
               entry.sprite.w == gridWidth && entry.sprite.h == gridHeight;
    });
    if (cached == caches.end()) {
        if (caches.size() == 8) caches.erase(caches.begin());
        caches.emplace_back();
        cached = caches.end() - 1;
    }
    auto &cache = *cached;
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        std::vector<Rect> blocked;
        const float armyScale = GetMapArmyRenderScale();
        for (int stack = 1; stack <= 4; ++stack) {
            float armyX = area->info.armyPos[0], armyY = area->info.armyPos[1];
            if (PlaceMapArmyBase(area, stack, armyX, armyY))
                blocked.push_back(Inflate({armyX - 60 * armyScale, armyY - 100 * armyScale,
                                          120 * armyScale, 132 * armyScale}, ARMY_GAP));
        }
        const auto &flag = placements[area->id];
        if (flag.visible)
            blocked.push_back(Inflate({flag.x - FLAG_WIDTH * flag.scale / 2,
                                      flag.y - FLAG_HEIGHT * flag.scale,
                                      FLAG_WIDTH * flag.scale, FLAG_HEIGHT * flag.scale}, ARMY_GAP));
        auto consider = [&](const Rect &region) {
            const float fit = std::min(1.0f, std::min(region.w / gridWidth, region.h / gridHeight));
            if (!(fit > 0)) return;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        };
        for (const auto &region : areaRegions[area->id]) {
            RectList free;
            free.Add(region);
            for (const auto &block : blocked) {
                RectList next;
                for (int i = 0; i < free.count; ++i) {
                    const auto &r = free.values[i];
                    if (!Intersects(r, block)) { next.Add(r); continue; }
                    const float left = std::max(r.x, block.x), right = std::min(r.x + r.w, block.x + block.w);
                    const float top = std::max(r.y, block.y), bottom = std::min(r.y + r.h, block.y + block.h);
                    next.Add({r.x, r.y, left - r.x, r.h});
                    next.Add({right, r.y, r.x + r.w - right, r.h});
                    next.Add({r.x, r.y, r.w, top - r.y});
                    next.Add({r.x, bottom, r.w, r.y + r.h - bottom});
                }
                free = next;
            }
            for (int i = 0; i < free.count; ++i) consider(free.values[i]);
        }
        if (!best.visible) {
            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = std::min(1.0f, std::min(region.w / gridWidth, region.h / gridHeight));
                if (!(fit > 0)) continue;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                std::vector<float> xs{std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth))};
                std::vector<float> ys{std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight))};
                for (const auto &block : blocked) {
                    xs.push_back(block.x - halfWidth); xs.push_back(block.x + block.w + halfWidth);
                    ys.push_back(block.y - halfHeight); ys.push_back(block.y + block.h + halfHeight);
                }
                for (float px : xs) for (float py : ys) {
                    const Rect bounds{px - halfWidth, py - halfHeight, halfWidth * 2, halfHeight * 2};
                    if (std::any_of(blocked.begin(), blocked.end(), [&](const Rect &r) { return Intersects(bounds, r); })) continue;
                    const float coveredWidth = std::max(0.0f, std::min(bounds.x + bounds.w, region.x + region.w) - std::max(bounds.x, region.x));
                    const float coveredHeight = std::max(0.0f, std::min(bounds.y + bounds.h, region.y + region.h) - std::max(bounds.y, region.y));
                    const float overflow = bounds.w * bounds.h - coveredWidth * coveredHeight;
                    const float distance = (px-x)*(px-x)+(py-y)*(py-y);
                    if (!best.visible || fit > best.scale || (fit == best.scale &&
                        (overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)))) {
                        best.x = px; best.y = py; best.scale = fit; best.visible = true;
                        bestDistance = distance; bestOverflow = overflow;
                    }
                }
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    return true;
}"###,
r###"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &caches = buildingPlacements[area->id];
    auto cached = std::find_if(caches.begin(), caches.end(), [&](const Cache &entry) {
        return entry.preferredX == x && entry.preferredY == y &&
               entry.sprite.w == gridWidth && entry.sprite.h == gridHeight;
    });
    if (cached == caches.end()) {
        if (caches.size() == 8) caches.erase(caches.begin());
        caches.emplace_back();
        cached = caches.end() - 1;
    }
    auto &cache = *cached;
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        std::vector<Rect> blocked;
        const float armyScale = GetMapArmyRenderScale();
        for (int stack = 1; stack <= 4; ++stack) {
            float armyX = area->info.armyPos[0], armyY = area->info.armyPos[1];
            if (PlaceMapArmyBase(area, stack, armyX, armyY))
                blocked.push_back(Inflate({armyX - 60 * armyScale, armyY - 100 * armyScale,
                                          120 * armyScale, 132 * armyScale}, ARMY_GAP));
        }
        const auto &flag = placements[area->id];
        if (flag.visible)
            blocked.push_back(Inflate({flag.x - FLAG_WIDTH * flag.scale / 2,
                                      flag.y - FLAG_HEIGHT * flag.scale,
                                      FLAG_WIDTH * flag.scale, FLAG_HEIGHT * flag.scale}, ARMY_GAP));
        auto consider = [&](const Rect &region) {
            const float fit = 1.0f;
            if (region.w < gridWidth || region.h < gridHeight) return;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        };
        for (const auto &region : areaRegions[area->id]) {
            RectList free;
            free.Add(region);
            for (const auto &block : blocked) {
                RectList next;
                for (int i = 0; i < free.count; ++i) {
                    const auto &r = free.values[i];
                    if (!Intersects(r, block)) { next.Add(r); continue; }
                    const float left = std::max(r.x, block.x), right = std::min(r.x + r.w, block.x + block.w);
                    const float top = std::max(r.y, block.y), bottom = std::min(r.y + r.h, block.y + block.h);
                    next.Add({r.x, r.y, left - r.x, r.h});
                    next.Add({right, r.y, r.x + r.w - right, r.h});
                    next.Add({r.x, r.y, r.w, top - r.y});
                    next.Add({r.x, bottom, r.w, r.y + r.h - bottom});
                }
                free = next;
            }
            for (int i = 0; i < free.count; ++i) consider(free.values[i]);
        }
        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = 1.0f;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);
                const auto clampX = [&](float value) { return std::max(region.x + insetX, std::min(value, region.x + region.w - insetX)); };
                const auto clampY = [&](float value) { return std::max(region.y + insetY, std::min(value, region.y + region.h - insetY)); };
                std::vector<float> xs{clampX(x)}, ys{clampY(y)};
                for (const auto &block : blocked) {
                    xs.push_back(clampX(block.x - halfWidth)); xs.push_back(clampX(block.x + block.w + halfWidth));
                    ys.push_back(clampY(block.y - halfHeight)); ys.push_back(clampY(block.y + block.h + halfHeight));
                }
                for (float px : xs) for (float py : ys) {
                    const Rect bounds{px - halfWidth, py - halfHeight, halfWidth * 2, halfHeight * 2};
                    float overlap = 0;
                    for (const auto &block : blocked)
                        overlap += std::max(0.0f, std::min(bounds.x + bounds.w, block.x + block.w) - std::max(bounds.x, block.x))
                                 * std::max(0.0f, std::min(bounds.y + bounds.h, block.y + block.h) - std::max(bounds.y, block.y));
                    const float coveredWidth = std::min(bounds.w, region.w);
                    const float coveredHeight = std::min(bounds.h, region.h);
                    const float overflow = bounds.w * bounds.h - coveredWidth * coveredHeight;
                    const float distance = (px-x)*(px-x)+(py-y)*(py-y);
                    if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow &&
                        (overlap < bestOverlap || (overlap == bestOverlap && distance < bestDistance)))) {
                        best.x = px; best.y = py; best.scale = fit; best.visible = true;
                        bestDistance = distance; bestOverflow = overflow; bestOverlap = overlap;
                    }
                }
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    return true;
}"###],
        after: r###"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &caches = buildingPlacements[area->id];
    auto cached = std::find_if(caches.begin(), caches.end(), [&](const Cache &entry) {
        return entry.preferredX == x && entry.preferredY == y &&
               entry.sprite.w == gridWidth && entry.sprite.h == gridHeight;
    });
    if (cached == caches.end()) {
        if (caches.size() == 8) caches.erase(caches.begin());
        caches.emplace_back();
        cached = caches.end() - 1;
    }
    auto &cache = *cached;
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        std::vector<Rect> blocked;
        const float armyScale = GetMapArmyRenderScale();
        for (int stack = 1; stack <= 4; ++stack) {
            float armyX = area->info.armyPos[0], armyY = area->info.armyPos[1];
            if (PlaceMapArmyBase(area, stack, armyX, armyY))
                blocked.push_back(Inflate({armyX - 60 * armyScale, armyY - 100 * armyScale,
                                          120 * armyScale, 132 * armyScale}, ARMY_GAP));
        }
        const auto &flag = placements[area->id];
        if (flag.visible)
            blocked.push_back(Inflate({flag.x - FLAG_WIDTH * flag.scale / 2,
                                      flag.y - FLAG_HEIGHT * flag.scale,
                                      FLAG_WIDTH * flag.scale, FLAG_HEIGHT * flag.scale}, ARMY_GAP));
        auto consider = [&](const Rect &region) {
            const float fit = 1.0f;
            if (region.w < gridWidth || region.h < gridHeight) return;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        };
        for (const auto &region : areaRegions[area->id]) {
            RectList free;
            free.Add(region);
            for (const auto &block : blocked) {
                RectList next;
                for (int i = 0; i < free.count; ++i) {
                    const auto &r = free.values[i];
                    if (!Intersects(r, block)) { next.Add(r); continue; }
                    const float left = std::max(r.x, block.x), right = std::min(r.x + r.w, block.x + block.w);
                    const float top = std::max(r.y, block.y), bottom = std::min(r.y + r.h, block.y + block.h);
                    next.Add({r.x, r.y, left - r.x, r.h});
                    next.Add({right, r.y, r.x + r.w - right, r.h});
                    next.Add({r.x, r.y, r.w, top - r.y});
                    next.Add({r.x, bottom, r.w, r.y + r.h - bottom});
                }
                free = next;
            }
            for (int i = 0; i < free.count; ++i) consider(free.values[i]);
        }
        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = 1.0f;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);
                const auto clampX = [&](float value) { return std::max(region.x + insetX, std::min(value, region.x + region.w - insetX)); };
                const auto clampY = [&](float value) { return std::max(region.y + insetY, std::min(value, region.y + region.h - insetY)); };
                std::vector<float> xs{clampX(x)}, ys{clampY(y)};
                for (const auto &block : blocked) {
                    xs.push_back(clampX(block.x - halfWidth)); xs.push_back(clampX(block.x + block.w + halfWidth));
                    ys.push_back(clampY(block.y - halfHeight)); ys.push_back(clampY(block.y + block.h + halfHeight));
                }
                for (float px : xs) for (float py : ys) {
                    const Rect bounds{px - halfWidth, py - halfHeight, halfWidth * 2, halfHeight * 2};
                    float overlap = 0;
                    for (const auto &block : blocked)
                        overlap += std::max(0.0f, std::min(bounds.x + bounds.w, block.x + block.w) - std::max(bounds.x, block.x))
                                 * std::max(0.0f, std::min(bounds.y + bounds.h, block.y + block.h) - std::max(bounds.y, block.y));
                    const float coveredWidth = std::min(bounds.w, region.w);
                    const float coveredHeight = std::min(bounds.h, region.h);
                    const float overflow = bounds.w * bounds.h - coveredWidth * coveredHeight;
                    const float distance = (px-x)*(px-x)+(py-y)*(py-y);
                    if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow &&
                        (overlap < bestOverlap || (overlap == bestOverlap && distance < bestDistance)))) {
                        best.x = px; best.y = py; best.scale = fit; best.visible = true;
                        bestDistance = distance; bestOverflow = overflow; bestOverlap = overlap;
                    }
                }
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    if (count > 1) {
        float nearestDistance = std::numeric_limits<float>::max(), nearestX = x, nearestY = y;
        for (const auto &region : areaRegions[area->id]) {
            const float px = std::max(region.x, std::min(x, region.x + region.w));
            const float py = std::max(region.y, std::min(y, region.y + region.h));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (distance < nearestDistance) {
                nearestDistance = distance; nearestX = px; nearestY = py;
            }
        }
        x = nearestX; y = nearestY;
    }
    return true;
}"###,
    },
];
