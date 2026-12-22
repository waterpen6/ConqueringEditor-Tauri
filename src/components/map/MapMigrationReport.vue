<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { MapMigrationReport } from "../../types/contracts";

const props = defineProps<{ reports: MapMigrationReport[] }>();
const selected = ref(0);
const limit = ref(100);
const report = computed(() => props.reports[selected.value] ?? props.reports[0]);
watch(() => props.reports, () => { selected.value = 0; limit.value = 100; });
watch(selected, () => { limit.value = 100; });
function areaIds(values: number[]): string {
  const preview = values.slice(0, 12).join('、');
  return values.length > 12 ? `${preview} 等 ${values.length} 个地块` : preview || '无';
}
</script>

<template>
  <section v-if="report" class="migration-report" aria-label="地图自动迁移报告">
    <div class="migration-report-heading">
      <strong>自动迁移明细</strong>
      <select v-if="reports.length > 1" v-model="selected" aria-label="查看地图迁移报告">
        <option v-for="(item, index) in reports" :key="item.mapId" :value="index">地图 #{{ item.mapId }}</option>
      </select>
    </div>
    <p>地图 #{{ report.mapId }}：{{ report.oldAreaCount }} → {{ report.newAreaCount }} 个地块；
      保留 {{ report.retained }}，重编号 {{ report.renumbered }}，拆分 {{ report.split }}，
      合并 {{ report.merged }}，新增 {{ report.added }}，删除 {{ report.removed }}。</p>
    <p>关联 {{ report.migratedScenarios }} 个剧本、{{ report.migratedArmies }} 支驻军、
      {{ report.migratedBuildings }} 座建筑，更新 {{ report.updatedReferences }} 处事件或胜利条件引用。</p>
    <ul v-if="report.conflicts.length" class="migration-conflicts" role="alert">
      <li v-for="(conflict, index) in report.conflicts" :key="index">{{ conflict }}</li>
    </ul>
    <details v-if="report.preservedObjects?.length">
      <summary>查看 {{ report.preservedObjects.length }} 项保留的原配置</summary>
      <p>地图变化后无法直接安置或需要取舍的配置保留在这里，可供继续编辑时参考。</p>
      <ol class="migration-changes">
        <li v-for="(item, index) in report.preservedObjects.slice(0, limit)" :key="index">
          <strong>{{ item.scope }} · 地块 {{ item.sourceAreaId }} · {{ item.kind }}</strong>
          <span v-if="item.countryId">{{ item.countryId }}</span>
          <details><summary>原配置内容</summary><pre>{{ JSON.stringify(item.state, null, 2) }}</pre></details>
        </li>
      </ol>
      <button v-if="limit < report.preservedObjects.length" type="button" class="button button--quiet" @click="limit += 100">继续显示</button>
    </details>
    <details v-if="report.changes.length">
      <summary>查看 {{ report.changes.length }} 条变化记录</summary>
      <ol class="migration-changes">
        <li v-for="(change, index) in report.changes.slice(0, limit)" :key="index">
          <strong>{{ change.scope }}</strong>
          <span v-if="change.sourceAreaIds.length || change.targetAreaIds.length">
            {{ areaIds(change.sourceAreaIds) }} → {{ areaIds(change.targetAreaIds) }}
          </span>
          <p>{{ change.detail }}</p>
        </li>
      </ol>
      <button v-if="limit < report.changes.length" type="button" class="button button--quiet" @click="limit += 100">继续显示</button>
    </details>
  </section>
</template>

<style scoped>
.migration-report { display: grid; gap: 8px; margin-top: 12px; padding: 12px; border: 1px solid var(--border-color, #626262); border-radius: 8px; }
.migration-report-heading { display: flex; gap: 12px; align-items: center; justify-content: space-between; flex-wrap: wrap; }
.migration-report p { margin: 0; line-height: 1.6; overflow-wrap: anywhere; }
.migration-conflicts { margin: 0; padding-left: 20px; color: var(--warning); }
.migration-changes { padding-left: 24px; display: grid; gap: 12px; }
.migration-changes li > span { margin-left: 10px; overflow-wrap: anywhere; }
.migration-changes pre { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 240px; overflow: auto; }
summary { cursor: pointer; padding-block: 6px; }
</style>
