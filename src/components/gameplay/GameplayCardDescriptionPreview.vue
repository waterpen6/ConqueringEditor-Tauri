<script setup lang="ts">
import { computed } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useResourceDisplayLayout } from '../../composables/use-resource-display-layout';
import type { ResourceDisplayId } from '../../types/gameplay-rules';
import { resourceDisplayNames } from '../../features/gameplay/resource-display';
import CanvasResizeHandles from '../common/CanvasResizeHandles.vue';
const props = withDefaults(defineProps<{ id:'cardTitle'|'cardBody'; moduleId:string; editable?:boolean; selected?:boolean; zoom?:number }>(),{zoom:1});
const emit=defineEmits<{select:[id:ResourceDisplayId]}>();
const workspace=useWorkspaceStore();
const {box,begin,beginResize,move,end,key}=useResourceDisplayLayout(props.moduleId,()=>props.id,()=>({editable:props.editable,zoom:props.zoom,scale:1}),()=>emit('select',props.id));
const building=computed(()=>workspace.gameplayRules?.buildings?.[0]);
const text=computed(()=>{
  if(props.id==='cardTitle')return building.value?.name??'步兵';
  if(!building.value)return '在己方地块部署部队，参与地面作战。';
  const b=building.value,resource=workspace.gameplayRules?.resources?.find(r=>r.id===b.resource);
  const intro=b.intro&&b.intro!==b.name+'：建造或升级，增加资源产量'?b.intro+'\n':'';
  return intro+'在己方地块建造或升级至1级，每回合提供'+(b.levels[0]?.income??0)+'点'+(resource?.name??'资源')+'。';
});
</script>
<template>
  <span v-if="workspace.gameplayRules?.resources?.length" class="resource-description-preview" :class="{'is-title':id==='cardTitle','is-editable':editable,'is-selected':selected}"
    :style="{left:box.x+'px',top:box.y+'px',width:box.width+'px',height:box.height+'px',fontSize:box.fontSize+'px',lineHeight:(box.fontSize+box.gap)+'px'}"
    :data-resource-layout="id" role="group" :tabindex="editable?0:undefined" :aria-label="id==='cardTitle'?'卡牌说明标题':'卡牌说明正文'"
    @pointerdown="begin" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end" @keydown="key">
    <span class="resource-description-copy">{{text}}</span>
    <span v-if="editable && selected" class="resource-edit-label">{{ resourceDisplayNames[id] }}</span>
    <CanvasResizeHandles v-if="editable && selected" :scale="zoom" :style="{inset:-5/zoom+'px'}" @resize-start="beginResize" />
  </span>
</template>
<style scoped>
.resource-description-preview{position:absolute;display:block;white-space:pre-wrap;color:#311f0b;font-family:'Noto Sans SC','Microsoft YaHei',sans-serif;pointer-events:none;}.resource-description-copy{position:absolute;inset:0;overflow:hidden;}.is-title{text-align:center;}.is-editable{pointer-events:auto;cursor:move;touch-action:none;outline:1px dashed var(--selection-guide);outline-offset:4px;}.is-editable.is-selected{outline:2px solid var(--accent);z-index:20;}
.resource-edit-label{position:absolute;bottom:calc(100% + 9px);left:0;white-space:nowrap;padding:3px 5px;border-radius:4px;background:var(--surface-solid);color:var(--text-primary);font:600 10px/1.3 sans-serif;box-shadow:var(--shadow-contact);pointer-events:none;}
.is-editable :deep(.canvas-resize-handles){inset:-4px;}
</style>
