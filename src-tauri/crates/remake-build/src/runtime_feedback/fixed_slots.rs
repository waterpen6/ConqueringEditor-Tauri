use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"void PrepareFixedFlagPlacements(CScene *scene) {
    const Sprite sprite{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH * 0.5f, FLAG_HEIGHT};
    const float scale = GetMapFlagRenderScale();
    const Rect footprint = SpriteBounds(0, 0, sprite, scale, scale);
    std::vector<MapAreaSpatialIndex::Entry> reservations;
    reservations.reserve(scene->areaCount * 6);
    const auto reserve = [&](const Rect &r) {
        reservations.push_back({{r.x, r.y, r.x + r.w, r.y + r.h}, static_cast<int>(reservations.size())});
    };
    for (int id = 0; id < scene->areaCount; ++id) {
        const auto area = scene->GetArea(id);
        if (area) {
            float x = area->info.armyPos[0], y = area->info.armyPos[1];
            PlaceMapArmyBase(area, std::max(1, std::min(4, area->armyCount)), x, y);
        }
        std::vector<Rect> bounds;
        CollectArmyObstacles(scene->GetArea(id), bounds);
        for (const auto &r : bounds) reserve(r);
    }
    armyReservations = reservations;
    armyReservationIndex.BuildEntries(armyReservations);
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area || !area->info.enable) continue;
        const auto reserveImage = [&](ecImage *image, float x, float y, float scale, int item, int count,
                                      Placement *anchor, const char *resource) {
            if (!image) return;
            const auto s = ImageSprite(image);
            x += (s.w / 2 - s.refX) * scale; y += (s.h / 2 - s.refY) * scale;
            float fit = 1;
            const bool placed = resource
                ? PlaceMapResourceBuilding(area, resource, item, count, s.w * scale, s.h * scale, x, y, fit)
                : PlaceMapBuildingGrid(area, item, count, s.w * scale, s.h * scale, x, y, fit);
            if (placed) {
                reserve({x - s.w * scale / 2, y - s.h * scale / 2, s.w * scale, s.h * scale});
                if (anchor) { anchor->x = x + (s.refX - s.w / 2)*scale; anchor->y = y + (s.refY - s.h / 2)*scale;
                    anchor->scale = scale; anchor->visible = true; }
            }
        };
        const float x = area->info.constructionPos[0], y = area->info.constructionPos[1];
        const float constructionScale = GetMapConstructionRenderScale();
        const auto found = Gameplay::runtime.buildings.find(id);
        int resourceCount = 0;
        if (Gameplay::runtime.initialized && found != Gameplay::runtime.buildings.end()) {
            for (const auto &b : Gameplay::config.buildings) if (found->second.count(b.id) && Gameplay::ResourceEnabled(b.resource)) ++resourceCount;
            int item = 0;
            for (const auto &b : Gameplay::config.buildings) {
                const auto level = found->second.find(b.id);
                if (level == found->second.end() || !Gameplay::ResourceEnabled(b.resource)) continue;
                reserveImage(g_GameRes.imageBuildmarkCity[std::min(4, std::max(1, level->second))-1], x, y, constructionScale, item++, resourceCount, nullptr, b.id.c_str());
            }
        }
        if (resourceCount == 0) {
            ecImage *image = nullptr;
            const int level = area->info.constructionLevel;
            if (area->info.constructionType == CITY && level >= 1 && level <= 4) image = g_GameRes.imageBuildmarkCity[level-1];
            else if (area->info.constructionType == INDUSTRY && level >= 1 && level <= 3) image = g_GameRes.imageBuildmarkFactory[level-1];
            else if (area->info.constructionType == AIRPORT) image = g_GameRes.imageBuildmarkAirport;
            if (image) reserveImage(image, x, y, constructionScale, 0, 1, &constructionAnchors[id], nullptr);
            else if (area->info.areaType == PORT) reserveImage(g_GameRes.imageBuildmarkPort, x, y, GetMapBuildingRenderScale(), 0, 1, &constructionAnchors[id], nullptr);
        }
        if (area->installationType > 0 && area->installationType <= 4)
            reserveImage(g_GameRes.imageBuildmarkInstalltion[area->installationType-1], area->info.installationPos[0],
                         area->info.installationPos[1], GetMapBuildingRenderScale(), 0, 1, &installationAnchors[id], nullptr);
    }
    MapAreaSpatialIndex index;
    index.BuildEntries(reservations);
    for (int areaId = 0; areaId < scene->areaCount; ++areaId) {
        CArea *area = scene->GetArea(areaId);
        const auto &regions = areaRegions[areaId];
        if (!area || regions.empty()) continue;
        MapAreaSpatialIndex::Bounds envelope{regions[0].x, regions[0].y, regions[0].x + regions[0].w, regions[0].y + regions[0].h};
        for (const auto &r : regions) {
            envelope.left = std::min(envelope.left, r.x); envelope.top = std::min(envelope.top, r.y);
            envelope.right = std::max(envelope.right, r.x + r.w); envelope.bottom = std::max(envelope.bottom, r.y + r.h);
        }
        envelope.left += footprint.x - ARMY_GAP; envelope.top += footprint.y - ARMY_GAP;
        envelope.right += footprint.x + footprint.w + ARMY_GAP; envelope.bottom += footprint.y + footprint.h + ARMY_GAP;
        obstacles.clear();
        const float mapWidth = scene->camera.mapSize[0];
        const int copies = WorldWrap::IsValid(mapWidth) ? 1 : 0;
        for (int copy = -copies; copy <= copies; ++copy) {
            const float offset = copy * mapWidth;
            queryIds.clear();
            index.Query({envelope.left + offset, envelope.top, envelope.right + offset, envelope.bottom}, queryIds);
            for (int id : queryIds) {
                const auto &b = reservations[id].bounds;
                const Rect r{b.left - offset, b.top, b.right - b.left, b.bottom - b.top};
                for (const auto &region : regions) {
                    const Rect possible{region.x + footprint.x, region.y + footprint.y,
                                        region.w + footprint.w, region.h + footprint.h};
                    if (Intersects(Inflate(possible, ARMY_GAP), r)) { obstacles.push_back(r); break; }
                }
            }
        }
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        obstacles.erase(std::unique(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            return a.x == b.x && a.y == b.y && a.w == b.w && a.h == b.h;
        }), obstacles.end());
        placements[areaId] = PlaceFlag(regions, sprite, area->info.constructionPos[0], area->info.constructionPos[1], scale);
    }
    obstacles.clear();
    queryIds.clear();
}"#####, r#####"Rect UnionBounds(const Rect &a, const Rect &b) {
    if (a.w <= 0 || a.h <= 0) return b;
    const float x = std::min(a.x, b.x), y = std::min(a.y, b.y);
    return {x, y, std::max(a.x+a.w, b.x+b.w)-x, std::max(a.y+a.h, b.y+b.h)-y};
}

Placement PlaceFixedObject(const std::vector<Rect> &regions, const Rect &footprint, float x, float y) {
    Placement best; best.x = x; best.y = y; best.scale = 1; best.visible = true;
    float bestOverflow = std::numeric_limits<float>::max(), bestOverlap = bestOverflow, bestDistance = bestOverflow;
    for (const auto &region : regions) for (bool contained : {true, false}) {
        const float left = region.x - (contained ? footprint.x : 0);
        const float top = region.y - (contained ? footprint.y : 0);
        const float right = region.x + region.w - (contained ? footprint.x+footprint.w : 0);
        const float bottom = region.y + region.h - (contained ? footprint.y+footprint.h : 0);
        const auto clampX = [&](float v) { return std::max(region.x, std::min(region.x+region.w,
            right >= left ? std::max(left, std::min(v, right)) : v)); };
        const auto clampY = [&](float v) { return std::max(region.y, std::min(region.y+region.h,
            bottom >= top ? std::max(top, std::min(v, bottom)) : v)); };
        std::vector<float> xs{clampX(x), clampX(left), clampX(right)}, ys{clampY(y), clampY(top), clampY(bottom)};
        for (const auto &b : obstacles) {
            xs.push_back(clampX(b.x-ARMY_GAP-footprint.x-footprint.w));
            xs.push_back(clampX(b.x+b.w+ARMY_GAP-footprint.x));
            ys.push_back(clampY(b.y-ARMY_GAP-footprint.y-footprint.h));
            ys.push_back(clampY(b.y+b.h+ARMY_GAP-footprint.y));
        }
        for (float px : xs) for (float py : ys) {
            const Rect bounds{px+footprint.x, py+footprint.y, footprint.w, footprint.h};
            const float covered = std::max(0.0f, std::min(bounds.x+bounds.w, region.x+region.w)-std::max(bounds.x, region.x))
                * std::max(0.0f, std::min(bounds.y+bounds.h, region.y+region.h)-std::max(bounds.y, region.y));
            const float overflow = bounds.w*bounds.h-covered;
            float overlap = 0;
            for (const auto &b : obstacles) {
                const Rect padded = Inflate(b, ARMY_GAP);
                overlap += std::max(0.0f, std::min(bounds.x+bounds.w, padded.x+padded.w)-std::max(bounds.x, padded.x))
                    * std::max(0.0f, std::min(bounds.y+bounds.h, padded.y+padded.h)-std::max(bounds.y, padded.y));
            }
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (overflow < bestOverflow || (overflow == bestOverflow && (overlap < bestOverlap
                || (overlap == bestOverlap && distance < bestDistance)))) {
                best.x = px; best.y = py; bestOverflow = overflow; bestOverlap = overlap; bestDistance = distance;
            }
        }
    }
    obstacles.push_back({best.x+footprint.x, best.y+footprint.y, footprint.w, footprint.h});
    return best;
}

void PrepareFixedFlagPlacements(CScene *scene) {
    const float armyScale = GetMapArmyRenderScale(), buildingScale = GetMapBuildingRenderScale();
    const float constructionScale = GetMapConstructionRenderScale(), flagScale = GetMapFlagRenderScale();
    Rect base{}, construction{}, installation{};
    float resourceWidth = 40.5f * constructionScale, resourceHeight = 45.5f * constructionScale;
    const auto extend = [&](Rect &bounds, ecImage *image, float scale) {
        if (image) bounds = UnionBounds(bounds, SpriteBounds(0, 0, ImageSprite(image), scale, scale));
    };
    for (int i = 0; i < 4; ++i) {
        extend(base, g_GameRes.imageUnitbaseGrey[i], armyScale);
        extend(construction, g_GameRes.imageBuildmarkCity[i], constructionScale);
        extend(installation, g_GameRes.imageBuildmarkInstalltion[i], buildingScale);
        if (const auto image = g_GameRes.imageBuildmarkCity[i]) {
            resourceWidth = std::max(resourceWidth, image->textureRect.w * constructionScale);
            resourceHeight = std::max(resourceHeight, image->textureRect.h * constructionScale);
        }
    }
    for (int i = 0; i < 3; ++i) extend(construction, g_GameRes.imageBuildmarkFactory[i], constructionScale);
    extend(construction, g_GameRes.imageBuildmarkAirport, constructionScale);
    extend(construction, g_GameRes.imageBuildmarkPort, buildingScale);
    Rect body = UnionBounds(base, {-30, -17*armyScale-12, 64, 7*armyScale+24});
    std::vector<std::string> explicitSprites;
    for (const auto &group : CObjectDef::Instance()->mapArmyDefList) if (group.second)
        for (const auto &entry : group.second->def) if (entry.second && !entry.second->sprite.empty())
            explicitSprites.push_back(entry.second->sprite);
    std::sort(explicitSprites.begin(), explicitSprites.end());
    const char *prefixes[] = {"soldier_", "panzer_", "cannon_", "rocketlauncher_", "tank_", "heavytank_",
        "eliteinfantry_", "destroyer_", "cruiser_", "battleship_", "aircraftcarrier_"};
    for (const auto &entry : g_GameRes.textureResArmy.image) {
        const std::string &name = entry.first;
        bool model = std::binary_search(explicitSprites.begin(), explicitSprites.end(), name)
            || name == "transportship.png" || name == "fighter.png" || name == "bomber.png" || name == "bomb.png";
        for (const char *prefix : prefixes) if (name.find(prefix) == 0) model = true;
        const auto image = entry.second;
        if (!model || !image) continue;
        const Sprite sprite{image->w, image->h, image->refx, image->refy};
        for (float direction : {-1.0f, 1.0f}) for (float offset : {10.0f, 17.0f})
            body = UnionBounds(body, SpriteBounds(0, -offset*armyScale, sprite, direction*armyScale, armyScale));
    }
    const Rect resource{-resourceWidth/2, -resourceHeight/2, resourceWidth, resourceHeight};
    std::vector<std::string> resourceIds;
    for (const auto &building : Gameplay::config.buildings)
        if (Gameplay::ResourceEnabled(building.resource)) resourceIds.push_back(building.id);
    std::sort(resourceIds.begin(), resourceIds.end());
    const Sprite flag{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH/2, FLAG_HEIGHT};
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area) continue;
        const auto &regions = areaRegions[id];
        obstacles.clear();
        auto &army = armyPlacements[id];
        army.placement = PlaceFixedObject(regions, base, area->info.armyPos[0], area->info.armyPos[1]);
        army.valid = true;
        obstacles[0] = {army.placement.x+body.x, army.placement.y+body.y, body.w, body.h};
        constructionAnchors[id] = PlaceFixedObject(regions, construction, area->info.constructionPos[0], area->info.constructionPos[1]);
        installationAnchors[id] = PlaceFixedObject(regions, installation, area->info.installationPos[0], area->info.installationPos[1]);
        for (const auto &key : resourceIds)
            resourceAnchors[id].emplace(key, PlaceFixedObject(regions, resource, area->info.constructionPos[0], area->info.constructionPos[1]));
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        placements[id] = PlaceFlag(regions, flag, area->info.constructionPos[0], area->info.constructionPos[1], flagScale);
    }
    obstacles.clear();
    queryIds.clear();
}"#####],
        after: r#####"Rect UnionBounds(const Rect &a, const Rect &b) {
    if (a.w <= 0 || a.h <= 0) return b;
    const float x = std::min(a.x, b.x), y = std::min(a.y, b.y);
    return {x, y, std::max(a.x+a.w, b.x+b.w)-x, std::max(a.y+a.h, b.y+b.h)-y};
}

float FixedObjectOverlap(const Rect &a, const Rect &b) {
    if (a.w <= 0 || a.h <= 0 || b.w <= 0 || b.h <= 0) return 0;
    return std::max(0.0f, std::min(a.x+a.w, b.x+b.w)-std::max(a.x, b.x)+ARMY_GAP)
        * std::max(0.0f, std::min(a.y+a.h, b.y+b.h)-std::max(a.y, b.y)+ARMY_GAP);
}

Rect FixedObjectBounds(const Rect &r, const Placement &p) { return {p.x+r.x, p.y+r.y, r.w, r.h}; }

Placement PlaceFixedObject(const std::vector<Rect> &regions, const Rect &footprint, const Rect &collision,
                           float x, float y, const std::vector<Rect> &blocked) {
    Placement best; best.x = x; best.y = y; best.scale = 1; best.visible = true;
    float bestOverflow = std::numeric_limits<float>::max(), bestOverlap = bestOverflow, bestDistance = bestOverflow;
    for (const auto &region : regions) for (bool contained : {true, false}) {
        const float left = region.x - (contained ? footprint.x : 0);
        const float top = region.y - (contained ? footprint.y : 0);
        const float right = region.x + region.w - (contained ? footprint.x+footprint.w : 0);
        const float bottom = region.y + region.h - (contained ? footprint.y+footprint.h : 0);
        const auto clampX = [&](float v) { return std::max(region.x, std::min(region.x+region.w,
            right >= left ? std::max(left, std::min(v, right)) : v)); };
        const auto clampY = [&](float v) { return std::max(region.y, std::min(region.y+region.h,
            bottom >= top ? std::max(top, std::min(v, bottom)) : v)); };
        std::vector<float> xs{clampX(x), clampX(left), clampX(right)}, ys{clampY(y), clampY(top), clampY(bottom)};
        for (const auto &b : blocked) {
            xs.push_back(clampX(b.x-ARMY_GAP-collision.x-collision.w));
            xs.push_back(clampX(b.x+b.w+ARMY_GAP-collision.x));
            ys.push_back(clampY(b.y-ARMY_GAP-collision.y-collision.h));
            ys.push_back(clampY(b.y+b.h+ARMY_GAP-collision.y));
        }
        for (float px : xs) for (float py : ys) {
            const Rect bounds{px+footprint.x, py+footprint.y, footprint.w, footprint.h};
            const float covered = std::max(0.0f, std::min(bounds.x+bounds.w, region.x+region.w)-std::max(bounds.x, region.x))
                * std::max(0.0f, std::min(bounds.y+bounds.h, region.y+region.h)-std::max(bounds.y, region.y));
            const float overflow = bounds.w*bounds.h-covered;
            float overlap = 0;
            const Rect visible{px+collision.x, py+collision.y, collision.w, collision.h};
            for (const auto &b : blocked) overlap += FixedObjectOverlap(visible, b);
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (overflow < bestOverflow || (overflow == bestOverflow && (overlap < bestOverlap
                || (overlap == bestOverlap && distance < bestDistance)))) {
                best.x = px; best.y = py; bestOverflow = overflow; bestOverlap = overlap; bestDistance = distance;
            }
        }
    }
    return best;
}

struct FixedObjectSlot { Rect contained, collision; float x, y; };

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {
    std::vector<Placement> authored;
    std::vector<int> indices;
    for (int i = 0; i < static_cast<int>(slots.size()); ++i) {
        Placement p; p.x = slots[i].x; p.y = slots[i].y; p.scale = 1; p.visible = true;
        authored.push_back(p); indices.push_back(i);
    }
    if (regions.empty()) return authored;
    const auto score = [&](const std::vector<Placement> &positions) {
        std::array<float, 3> result{{0, 0, 0}};
        for (int i : indices) {
            const auto &slot = slots[i]; const auto &p = positions[i];
            const Rect bounds = FixedObjectBounds(slot.contained, p);
            float covered = 0;
            for (const auto &r : regions) covered = std::max(covered,
                std::max(0.0f, std::min(bounds.x+bounds.w, r.x+r.w)-std::max(bounds.x, r.x))
                * std::max(0.0f, std::min(bounds.y+bounds.h, r.y+r.h)-std::max(bounds.y, r.y)));
            result[0] += bounds.w*bounds.h-covered;
            for (int j = 0; j < i; ++j)
                result[1] += FixedObjectOverlap(FixedObjectBounds(slot.collision, p), FixedObjectBounds(slots[j].collision, positions[j]));
            result[2] += (p.x-slot.x)*(p.x-slot.x)+(p.y-slot.y)*(p.y-slot.y);
        }
        return result;
    };
    const auto arrange = [&](const std::vector<int> &order) {
        auto positions = authored; std::vector<Rect> blocked;
        for (int i : order) {
            const auto &s = slots[i];
            positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);
            blocked.push_back(FixedObjectBounds(s.collision, positions[i]));
        }
        return positions;
    };
    auto best = arrange(indices); auto bestScore = score(best);
    if (bestScore[1] == 0) return best;
    auto rotated = indices; std::rotate(rotated.begin(), rotated.begin()+1, rotated.end());
    auto reversed = indices; std::reverse(reversed.begin(), reversed.end());
    for (const auto &order : {rotated, reversed}) {
        auto candidate = arrange(order); const auto value = score(candidate);
        if (value < bestScore) { best = std::move(candidate); bestScore = value; }
    }
    for (int pass = 0; pass < 3 && bestScore[1] > 0; ++pass) {
        bool changed = false;
        for (int i : indices) {
            const auto &s = slots[i]; std::vector<Rect> blocked;
            for (int j : indices) if (i != j) blocked.push_back(FixedObjectBounds(slots[j].collision, best[j]));
            auto candidate = best;
            candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);
            const auto value = score(candidate);
            if (value < bestScore) { best = std::move(candidate); bestScore = value; changed = true; }
        }
        if (!changed) break;
    }
    return best;
}

void PrepareFixedFlagPlacements(CScene *scene) {
    const float armyScale = GetMapArmyRenderScale(), buildingScale = GetMapBuildingRenderScale();
    const float constructionScale = GetMapConstructionRenderScale(), flagScale = GetMapFlagRenderScale();
    Rect base{}, construction{}, installation{};
    float resourceWidth = 40.5f * constructionScale, resourceHeight = 45.5f * constructionScale;
    const auto extend = [&](Rect &bounds, ecImage *image, float scale) {
        if (image) bounds = UnionBounds(bounds, SpriteBounds(0, 0, ImageSprite(image), scale, scale));
    };
    for (int i = 0; i < 4; ++i) {
        extend(base, g_GameRes.imageUnitbaseGrey[i], armyScale);
        extend(construction, g_GameRes.imageBuildmarkCity[i], constructionScale);
        extend(installation, g_GameRes.imageBuildmarkInstalltion[i], buildingScale);
        if (const auto image = g_GameRes.imageBuildmarkCity[i]) {
            resourceWidth = std::max(resourceWidth, image->textureRect.w * constructionScale);
            resourceHeight = std::max(resourceHeight, image->textureRect.h * constructionScale);
        }
    }
    for (int i = 0; i < 3; ++i) extend(construction, g_GameRes.imageBuildmarkFactory[i], constructionScale);
    extend(construction, g_GameRes.imageBuildmarkAirport, constructionScale);
    extend(construction, g_GameRes.imageBuildmarkPort, buildingScale);
    Rect body = UnionBounds(base, {-30, -17*armyScale-12, 64, 7*armyScale+24});
    std::vector<std::string> explicitSprites;
    for (const auto &group : CObjectDef::Instance()->mapArmyDefList) if (group.second)
        for (const auto &entry : group.second->def) if (entry.second && !entry.second->sprite.empty())
            explicitSprites.push_back(entry.second->sprite);
    std::sort(explicitSprites.begin(), explicitSprites.end());
    const char *prefixes[] = {"soldier_", "panzer_", "cannon_", "rocketlauncher_", "tank_", "heavytank_",
        "eliteinfantry_", "destroyer_", "cruiser_", "battleship_", "aircraftcarrier_"};
    for (const auto &entry : g_GameRes.textureResArmy.image) {
        const std::string &name = entry.first;
        bool model = std::binary_search(explicitSprites.begin(), explicitSprites.end(), name)
            || name == "transportship.png" || name == "fighter.png" || name == "bomber.png" || name == "bomb.png";
        for (const char *prefix : prefixes) if (name.find(prefix) == 0) model = true;
        const auto image = entry.second;
        if (!model || !image) continue;
        const Sprite sprite{image->w, image->h, image->refx, image->refy};
        for (float direction : {-1.0f, 1.0f}) for (float offset : {10.0f, 17.0f})
            body = UnionBounds(body, SpriteBounds(0, -offset*armyScale, sprite, direction*armyScale, armyScale));
    }
    const Rect resource{-resourceWidth/2, -resourceHeight/2, resourceWidth, resourceHeight};
    std::vector<std::string> resourceIds;
    for (const auto &building : Gameplay::config.buildings)
        if (Gameplay::ResourceEnabled(building.resource)) resourceIds.push_back(building.id);
    std::sort(resourceIds.begin(), resourceIds.end());
    const Sprite flag{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH/2, FLAG_HEIGHT};
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area) continue;
        const auto &regions = areaRegions[id];
        const float armyX = area->info.armyPos[0], armyY = area->info.armyPos[1];
        const float constructionX = area->info.constructionPos[0], constructionY = area->info.constructionPos[1];
        const float installationX = area->info.installationPos[0], installationY = area->info.installationPos[1];
        std::vector<FixedObjectSlot> slots{
            {base, body, armyX, armyY}, {construction, construction, constructionX, constructionY},
            {installation, installation, installationX, installationY}};
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
        const auto positions = PackFixedMapObjects(regions, slots);
        armyPlacements[id].placement = positions[0]; armyPlacements[id].valid = true;
        constructionAnchors[id] = positions[1]; installationAnchors[id] = positions[2];
        for (std::size_t i = 0; i < resourceIds.size(); ++i) resourceAnchors[id].emplace(resourceIds[i], positions[i+3]);
        obstacles.clear();
        for (std::size_t i = 0; i < slots.size(); ++i) obstacles.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        placements[id] = PlaceFlag(regions, flag, area->info.constructionPos[0], area->info.constructionPos[1], flagScale);
    }
    obstacles.clear();
    queryIds.clear();
}"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"                const float insetX = 0;
                const float insetY = 0;"#####],
        after: r#####"                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"                std::vector<float> xs{clampX(x), region.x, region.x + region.w}, ys{clampY(y), region.y, region.y + region.h};"#####],
        after: r#####"                std::vector<float> xs{clampX(x), clampX(region.x), clampX(region.x + region.w)}, ys{clampY(y), clampY(region.y), clampY(region.y + region.h)};"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"                    if (!best.visible || overlap < bestOverlap || (overlap == bestOverlap &&
                        (overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)))) {"#####],
        after: r#####"                    if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow &&
                        (overlap < bestOverlap || (overlap == bestOverlap && distance < bestDistance)))) {"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"    if (!PlaceMapBuildingGrid(area, index, count, width, height, x, y, scale)) return false;
    Placement placement; placement.x = x; placement.y = y; placement.scale = 1; placement.visible = true;
    anchors.emplace(id, placement);
    return true;"#####],
        after: r#####"    if (layoutPrepared) return false;
    if (!PlaceMapBuildingGrid(area, index, count, width, height, x, y, scale)) return false;
    Placement placement; placement.x = x; placement.y = y; placement.scale = 1; placement.visible = true;
    anchors.emplace(id, placement);
    return true;"#####,
    },
];
