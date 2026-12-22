interface MapEditWorkspace {
  projectSessionGeneration: number;
}

interface EditQueue {
  pending: number;
  waiters: ((saved: boolean) => void)[];
  failed: boolean;
}



const queues = new WeakMap<MapEditWorkspace, EditQueue>();

export async function enqueueMapEdit(workspace: MapEditWorkspace, save: () => Promise<boolean>): Promise<boolean> {
  let queue = queues.get(workspace);
  if (!queue) {
    queue = { pending: 0, waiters: [], failed: false };
    queues.set(workspace, queue);
  }
  const session = workspace.projectSessionGeneration;
  queue.pending += 1;
  try {
    
    const saved = await save();
    const accepted = saved && workspace.projectSessionGeneration === session;
    if (!accepted) queue.failed = true;
    return accepted;
  } catch (error) {
    queue.failed = true;
    throw error;
  } finally {
    queue.pending -= 1;
    if (!queue.pending) {
      queues.delete(workspace);
      for (const resolve of queue.waiters) resolve(!queue.failed);
    }
  }
}

export function flushMapEdits(workspace: MapEditWorkspace): Promise<boolean> {
  const queue = queues.get(workspace);
  return queue ? new Promise(resolve => queue.waiters.push(resolve)) : Promise.resolve(true);
}
