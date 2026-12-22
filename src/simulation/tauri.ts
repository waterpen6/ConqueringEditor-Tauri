import { Channel, invoke } from "@tauri-apps/api/core";
import type { CommandEnvelope, CommandResult } from "../types/contracts";
import type {
  SimulationAccepted,
  SimulationAttachment,
  SimulationEngineStatus,
  SimulationEvent,
  SimulationProbePayload,
  StartSimulationPayload
} from "./contracts";

const activeSimulationChannels = new Set<Channel<SimulationEvent>>();

function createRequest<T>(
  operationId: string,
  revision: number | undefined,
  payload: T
): CommandEnvelope<T> {
  return {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
}

function createOperationId(prefix: string): string {
  return `${prefix}-${crypto.randomUUID()}`;
}

export async function probeSimulationEngine(
  payload: SimulationProbePayload
): Promise<CommandResult<SimulationEngineStatus>> {
  return invoke<CommandResult<SimulationEngineStatus>>("probe_simulation_engine", {
    request: createRequest(createOperationId("simulation-probe"), undefined, payload)
  });
}

export interface SimulationStart {
  jobId: string;
  accepted: Promise<CommandResult<SimulationAccepted>>;
}

export function startSimulation(
  revision: number,
  payload: StartSimulationPayload,
  onEvent: (event: SimulationEvent) => void
): SimulationStart {
  const jobId = createOperationId("simulation");
  const channel = new Channel<SimulationEvent>((event) => {
    onEvent(event);
    if (event.type === "jobFinished") {
      activeSimulationChannels.delete(channel);
    }
  });
  activeSimulationChannels.add(channel);
  const accepted = invoke<CommandResult<SimulationAccepted>>("start_simulation", {
    request: createRequest(jobId, revision, payload),
    onEvent: channel
  }).catch((error: unknown) => {
    activeSimulationChannels.delete(channel);
    throw error;
  });
  return { jobId, accepted };
}

export async function resumeSimulation(
  afterSequence: number,
  onEvent: (event: SimulationEvent) => void
): Promise<CommandResult<SimulationAttachment | null>> {
  const channel = new Channel<SimulationEvent>((event) => {
    onEvent(event);
    if (event.type === "jobFinished") {
      activeSimulationChannels.delete(channel);
    }
  });
  activeSimulationChannels.add(channel);
  return invoke<CommandResult<SimulationAttachment | null>>("resume_simulation", {
    request: createRequest(createOperationId("simulation-resume"), 0, { afterSequence }),
    onEvent: channel
  }).then((result) => {
    if (!result.value) activeSimulationChannels.delete(channel);
    return result;
  }).catch((error: unknown) => {
    activeSimulationChannels.delete(channel);
    throw error;
  });
}

export async function cancelSimulation(
  revision: number,
  targetJobId: string
): Promise<CommandResult<boolean>> {
  return invoke<CommandResult<boolean>>("cancel_simulation", {
    request: createRequest(createOperationId("simulation-cancel"), revision, {
      targetJobId
    })
  });
}
