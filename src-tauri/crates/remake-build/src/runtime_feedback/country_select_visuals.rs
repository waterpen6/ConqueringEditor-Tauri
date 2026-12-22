use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/SelectCountry.cpp",
        before: &[r####"    if (!IsCountrySelectNewPageActive()) {
        GUIRect item{};
        this->GetAbsRect(item);
        ecImage *flag = this->imageButton;
        if (flag == nullptr || flag->texture == nullptr ||
            flag->textureRect.w <= 0 || flag->textureRect.h <= 0) return;
        const auto *list = static_cast<const GUICountryList *>(this->parent);
        const float pitch = list != nullptr && list->dyCountryItem > 0.0f
                ? list->dyCountryItem : item.h + 5.0f;
        const float scale = std::min(1.0f, std::max(1.0f, pitch - 3.0f) / flag->textureRect.h);
        const float width = flag->textureRect.w * scale;
        const float height = flag->textureRect.h * scale;
        const float x = item.x + (item.w - width) * 0.5f;
        const float y = item.y - flag->textureRect.refy * scale;
        flag->SetColor(this->selected || this->touched ? 0xffffffffu : 0xffaaaaaau, -1);
        flag->RenderStretch(x, y, x + width, y + height);
        flag->SetColor(0xffffffffu, -1);
        if (this->selected)
            ecGraphics::Instance()->RenderRect(x, y + height + 1.0f, width, 2.0f, 0xfff7d36bu);
        if (this->imageSmallRankstar != nullptr)
            for (int i = 0; i < this->rankStar; ++i)
                this->imageSmallRankstar->Render(x + 5.0f + i * 8.0f, y + height - 5.0f);
        return;
    }"####],
        after: r####"    if (!IsCountrySelectNewPageActive()) {
        easytech_ZN14GUICountryItem8OnRenderEv(this);
        return;
    }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SelectCountry.cpp",
        before: &[r####"    RenderCountrySelectFlag(flag, drawRect, alpha, color, customFlag);
    if (selected) {
        ecGraphics *graphics = ecGraphics::Instance();
        if (graphics != nullptr)
            graphics->RenderRect(drawRect.x + 4.0f,
                                 drawRect.y + drawRect.h - 4.0f,
                                 std::max(1.0f, drawRect.w - 8.0f),
                                 2.0f, 0xFFF7D36Bul);
    }
}"####],
        after: r####"    RenderCountrySelectFlag(flag, drawRect, alpha, color, customFlag);
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ConquestScenarioFlags.cpp",
        before: &[r####"    if (countries == nullptr) return true;
    for (TiXmlElement *country"####],
        after: r####"    if (countries == nullptr) return true;
    char definitionName[64];
    ::snprintf(definitionName, sizeof(definitionName), "conquest %d", conquestId + 1);
    const ConquestDef *definition = CObjectDef::Instance()->GetConquestDef(definitionName);
    for (TiXmlElement *country"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ConquestScenarioFlags.cpp",
        before: &[r####"        flag.scale = 0.8f;
        flags.push_back(flag);"####],
        after: r####"        flag.scale = 1.0f;
        if (definition != nullptr) {
            for (const FlagInfo *configured : definition->flag) {
                if (configured != nullptr && configured->name == flag.name
                    && std::isfinite(configured->scale) && configured->scale > 0.0f) {
                    flag.scale = configured->scale;
                    flag.rot = configured->rot;
                    break;
                }
            }
        }
        flags.push_back(flag);"####,
    },
];
