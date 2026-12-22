use super::*;

impl WorkspaceService {
    pub(super) fn restore_event_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::EventDocument {
                before_contract,
                after_contract,
                before,
                after,
                before_popup_layout,
                after_popup_layout,
                ..
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_document,
                    expected_current_popup_layout,
                    target_path,
                    target_contract,
                    expected_target_document,
                    expected_target_popup_layout,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_popup_layout.as_deref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_popup_layout.as_deref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_popup_layout.as_deref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_popup_layout.as_deref(),
                    ),
                };
                let imported = self
                    .imported_event_documents
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的事件工作副本已失效"))?;
                if &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || &imported.document != expected_current_document
                    || imported.popup_layout.as_ref() != expected_current_popup_layout
                {
                    return Err(history_conflict("当前事件工作副本与语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_events_xml_inspection(target_path, target_contract)?;
                if &inspection.document != expected_target_document
                    || inspection.popup_layout.as_ref() != expected_target_popup_layout
                {
                    return Err(history_conflict("事件历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_event_documents
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时事件注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.document = inspection.document;
                imported.popup_layout = inspection.popup_layout;
                Ok(())
            }
            _ => Err(CommandError::internal("历史恢复分派与语义编辑类型不一致")),
        }
    }
}
