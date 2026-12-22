use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r######"    for (auto i: this->areaIdList) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here != nullptr && area_here->armyCount > 0) {
            return true;
        }
    }
    return false;
}

void CCountry::BeConquestedBy(struct CCountry *byCountry) {
    for (auto i: this->areaIdList) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here == nullptr) {
            continue;
        }
        area_here->ClearAllArmy();
        if (!area_here->info.sea) {
            g_Scene.SetAreaCountry(i, byCountry);
        } else {
            g_Scene.SetAreaCountry(i, nullptr);
        }
    }
    this->areaIdList.clear();
    this->capitalIdList.clear();
    InvalidateDiplomacyReport();
}

"######],
        after: r######"    for (auto i: this->areaIdList) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here != nullptr && area_here->armyCount > 0) {
            return true;
        }
    }
    return false;
}

void CCountry::BeConquestedBy(struct CCountry *byCountry) {
    // Ownership callbacks must see both country lists updated, as for normal occupation.
    const auto conqueredAreas = this->areaIdList;
    for (auto i: conqueredAreas) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here == nullptr) {
            continue;
        }
        area_here->ClearAllArmy();
        this->RemoveArea(i);
        if (!area_here->info.sea) {
            if (byCountry != nullptr) byCountry->AddArea(i);
            g_Scene.SetAreaCountry(i, byCountry);
        } else {
            g_Scene.SetAreaCountry(i, nullptr);
        }
    }
    this->areaIdList.clear();
    this->capitalIdList.clear();
    InvalidateDiplomacyReport();
}

"######,
    },
];
