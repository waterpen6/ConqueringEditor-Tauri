use std::collections::{BTreeMap,BTreeSet};
use domain::{CommandError,GameplayRules,MapMigrationReport,MapResourceEconomy,ResourceAmount,ResourceAreaYield,ResourceMapRules,ObjectiveAreaScope,ObjectiveKind,MAX_RESOURCE_VALUE};
use crate::MapAreaMigration;

fn conflict(message:impl Into<String>)->CommandError{CommandError::new("MAP_MIGRATION_CONFLICT",message,false)}
fn values(rows:&[ResourceAreaYield])->BTreeMap<u32,BTreeMap<String,u32>>{rows.iter().map(|r|(r.area_id,r.values.iter().map(|v|(v.resource.clone(),v.amount)).collect())).collect()}
fn rows(values:BTreeMap<u32,BTreeMap<String,u32>>)->Vec<ResourceAreaYield>{values.into_iter().filter(|(_,v)|!v.is_empty()).map(|(area_id,v)|ResourceAreaYield{area_id,values:v.into_iter().map(|(resource,amount)|ResourceAmount{resource,amount}).collect()}).collect()}
fn allocate(source:&[ResourceAreaYield],migration:&MapAreaMigration,report:&mut MapMigrationReport)->Result<Vec<ResourceAreaYield>,CommandError>{
    let mut result=BTreeMap::<u32,BTreeMap<String,u32>>::new();
    for row in source {
        let weights=migration.targets.get(&row.area_id).ok_or_else(||conflict(format!("资源收益引用未知地块 {}",row.area_id)))?;
        for value in &row.values {
            if weights.is_empty()&&value.amount>0{return Err(conflict(format!("地块 {} 的资源 {} 收益没有后继",row.area_id,value.resource)));}
            for (target,amount) in crate::distribute_map_income(value.amount as i32,weights){
                let total=result.entry(target).or_default().entry(value.resource.clone()).or_default();
                let sum=u64::from(*total)+amount as u64;
                if sum>u64::from(MAX_RESOURCE_VALUE){report.record("自定义资源收益",vec![row.area_id],vec![target],format!("{} 合并收益 {sum} 超出格式上限，自动保留上限 {MAX_RESOURCE_VALUE}，原配置保留于备份",value.resource));}
                *total=sum.min(u64::from(MAX_RESOURCE_VALUE)) as u32;
            }
        }
    }
    Ok(rows(result))
}

pub type ResourceBuildingMigration = BTreeMap<(String,u32),(Option<u32>,String)>;

pub fn migrate_gameplay_map(rules:&mut GameplayRules,map_id:u32,migration:&MapAreaMigration,exchange:Option<&MapResourceEconomy>,placements:&ResourceBuildingMigration,report:&mut MapMigrationReport)->Result<(),CommandError>{
    let before=rules.maps.iter().find(|m|m.map_id==map_id).map(|m|m.areas.clone()).unwrap_or_default();
    let known: BTreeSet<_>=rules.resources.iter().map(|r|r.id.clone()).collect();
    if let Some(data)=exchange{
        for r in &data.definitions.resources{if !rules.resources.iter().any(|v|v.id==r.id){rules.resources.push(r.clone());}}
        for b in &data.definitions.buildings{if !rules.buildings.iter().any(|v|v.id==b.id){if rules.buildings.iter().any(|v|v.card_id==b.card_id){return Err(conflict(format!("导回建筑卡编号 {} 与已有建筑冲突",b.card_id)));}rules.buildings.push(b.clone());}}
    }
    let mut shared=values(&allocate(&before,migration,report)?);
    if let Some(data)=exchange{
        let baseline=values(&allocate(&data.baseline,migration,report)?);
        for row in &data.areas{for amount in &row.values{
            let explicit=data.edits.get(&row.area_id).is_some_and(|v|v.contains(&amount.resource))||!known.contains(&amount.resource);
            if !explicit{continue;}
            let old=baseline.get(&row.area_id).and_then(|v|v.get(&amount.resource)).copied().unwrap_or(0);
            let current=shared.get(&row.area_id).and_then(|v|v.get(&amount.resource)).copied().unwrap_or(0);
            if known.contains(&amount.resource)&&current!=old&&current!=amount.amount{return Err(conflict(format!("地块 {} 的资源 {} 在两个编辑器中都已修改",row.area_id,amount.resource)));}
            shared.entry(row.area_id).or_default().insert(amount.resource.clone(),amount.amount);
            report.record("自定义资源收益",vec![],vec![row.area_id],format!("{}：{} → {}（地图编辑器显式修改）",amount.resource,current,amount.amount));
        }}
    }
    let old_shared=values(&before);
    for scenario in rules.scenarios.iter_mut().filter(|s|s.map_id==map_id){
        let overridden=values(&scenario.yields);
        let mut effective=old_shared.clone();
        for (area,values) in &overridden{effective.entry(*area).or_default().extend(values.clone());}
        let allocated=values(&allocate(&rows(effective),migration,report)?);
        let mut next=BTreeMap::<u32,BTreeMap<String,u32>>::new();
        for (area,resources) in &overridden{
            let targets=migration.targets.get(area).ok_or_else(||conflict("剧本资源覆盖引用未知地块"))?;
            for target in targets.keys(){for resource in resources.keys(){let amount=allocated.get(target).and_then(|v|v.get(resource)).copied().unwrap_or(0);next.entry(*target).or_default().insert(resource.clone(),amount);}}
        }
        scenario.yields=rows(next);
        let mut slots=BTreeSet::new();
        let mut occupied_sources=BTreeMap::new();
        let mut buildings=Vec::new();
        for mut building in std::mem::take(&mut scenario.buildings){
            let source=building.area_id;
            let placement=placements.get(&(scenario.file.clone(),source));
            if let Some((None,owner))=placement{
                report.preserve(&scenario.file,source,"资源建筑",owner,&building,"新地图没有满足归属、海陆和互斥要求的建筑槽")?;
                continue;
            }
            let target=placement.and_then(|(target,_)|*target).or_else(||migration.primary.get(&source).copied())
                .ok_or_else(||conflict(format!("剧本 {} 的资源建筑 {} 没有后继地块",scenario.file,building.building)))?;
            if let Some(previous)=occupied_sources.insert(target,source){
                if previous!=source{return Err(conflict(format!("剧本 {} 的不同地块建筑合并到地块 {target}；建筑互斥，请先选择要保留的建筑，原工程未修改",scenario.file)));}
            }
            if !slots.insert((target,building.building.clone())){return Err(conflict(format!("剧本 {} 的同类资源建筑合并到地块 {target}，不能无损保留",scenario.file)));}
            building.area_id=target;
            if source!=target{report.record(format!("{} 资源建筑",scenario.file),vec![source],vec![target],format!("{} 等级 {} 保留",building.building,building.level));report.migrated_buildings+=1;}
            buildings.push(building);
        }
        scenario.buildings=buildings;
        for group in [&mut scenario.victory,&mut scenario.great_victory].into_iter().flatten(){for condition in &mut group.conditions{
            if matches!(condition.kind,ObjectiveKind::OccupyAreas|ObjectiveKind::HoldAreas)&&condition.scope!=ObjectiveAreaScope::Specified {
                report.record(format!("{} 动态胜利范围",scenario.file),vec![],vec![],format!("条件 {} 将按新地图的开放状态、海陆范围及开局归属重新确定目标；旧存档继续使用保存的目标快照",condition.id));
            }
            if !matches!(condition.kind,ObjectiveKind::OccupyAreas|ObjectiveKind::HoldAreas)||condition.scope!=ObjectiveAreaScope::Specified{continue;}
            let sources=condition.area_ids.clone();let mut targets=BTreeSet::new();
            for source in &sources{
                let mapped=migration.targets.get(source).filter(|v|!v.is_empty()).ok_or_else(||conflict(format!("剧本 {} 胜利目标地块 {source} 没有后继",scenario.file)))?;
                targets.extend(mapped.keys().copied());
            }
            condition.area_ids=targets.into_iter().collect();
            if sources!=condition.area_ids{report.record(format!("{} 组合胜利条件",scenario.file),sources,condition.area_ids.clone(),"目标范围按全部后继地块迁移");report.updated_references+=1;}
        }}
    }
    let after=rows(shared);
    if before!=after{report.record("自定义资源收益",before.iter().map(|r|r.area_id).collect(),after.iter().map(|r|r.area_id).collect(),"按地块来源比例拆分、合并求和；剧本覆盖单独继承");}
    if let Some(existing)=rules.maps.iter_mut().find(|m|m.map_id==map_id){existing.areas=after;}else if !after.is_empty(){rules.maps.push(ResourceMapRules{map_id,areas:after});}
    rules.validate()?;
    Ok(())
}
