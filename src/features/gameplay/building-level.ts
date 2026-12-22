import type { ResourceBuildingDefinition, ResourceDefinition } from '../../types/gameplay-rules';

export function resourceBuildingIcon(building: ResourceBuildingDefinition, resources: readonly ResourceDefinition[] = [], level?: number): string {
  return (level ? building.levels[level - 1]?.icon : undefined) || building.icon
    || resources.find(resource => resource.id === building.resource)?.icon || '';
}
