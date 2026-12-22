import { Application } from "pixi.js";

export interface SharedMapSurface {
  readonly width: number;
  readonly height: number;
  readonly resolution: number;
}

export interface SharedMapApplicationCallbacks {
  readonly onOwnershipLost: () => void;
  readonly onOwnershipAvailable?: () => void;
  readonly onContextInvalidated: (wasActive: boolean) => void;
}

interface SharedMapClient {
  readonly callbacks: SharedMapApplicationCallbacks;
  readonly host: HTMLElement;
  activation: number;
}

class SharedMapApplicationRuntime {
  private readonly clients = new Map<symbol, SharedMapClient>();
  private application: Application | null = null;
  private initialization: Promise<Application> | null = null;
  private activeOwner: symbol | null = null;
  private activationSequence = 0;
  private resetting = false;
  private restorationQueued = false;

  async acquire(
    owner: symbol,
    host: HTMLElement,
    surface: SharedMapSurface,
    callbacks: SharedMapApplicationCallbacks
  ): Promise<Application> {
    const activation = ++this.activationSequence;
    this.clients.set(owner, { callbacks, host, activation });
    let application: Application;
    try {
      application = await this.ensureApplication(surface);
    } catch (error) {
      if (this.clients.get(owner)?.activation === activation) {
        this.clients.delete(owner);
      }
      throw error;
    }
    if (this.clients.get(owner)?.activation !== activation) {
      this.destroyApplicationIfUnused();
      throw new Error("共享地图渲染器请求已失效");
    }
    
    
    if (!isVisibleHost(host)) {
      throw new Error("地图容器当前不可见");
    }

    const previousOwner = this.activeOwner;
    if (previousOwner !== null && previousOwner !== owner) {
      this.activeOwner = null;
      this.clients.get(previousOwner)?.callbacks.onOwnershipLost();
    }

    this.activeOwner = owner;
    const normalized = normalizeSurface(surface);
    application.renderer.resize(
      normalized.width,
      normalized.height,
      normalized.resolution
    );
    host.prepend(application.canvas);
    return application;
  }

  deactivate(owner: symbol): void {
    const client = this.clients.get(owner);
    if (client) client.activation = ++this.activationSequence;
    if (this.activeOwner !== owner) return;
    this.activeOwner = null;
    const application = this.application;
    if (!application) return;
    application.canvas.remove();
    application.renderer.resize(1, 1, 1);
    this.restoreVisibleOwner(owner);
  }

  release(owner: symbol): void {
    this.deactivate(owner);
    this.clients.delete(owner);
    this.destroyApplicationIfUnused();
    this.restoreVisibleOwner();
  }

  private restoreVisibleOwner(excludedOwner?: symbol): void {
    if (this.restorationQueued) return;
    this.restorationQueued = true;
    queueMicrotask(() => {
      this.restorationQueued = false;
      if (this.activeOwner !== null || this.resetting || !this.application) return;
      const client = [...this.clients.entries()]
        .filter(([owner, candidate]) => owner !== excludedOwner && isVisibleHost(candidate.host))
        .sort((left, right) => right[1].activation - left[1].activation)[0]?.[1];
      client?.callbacks.onOwnershipAvailable?.();
    });
  }

  isActiveOwner(owner: symbol): boolean {
    return this.activeOwner === owner;
  }

  private async ensureApplication(surface: SharedMapSurface): Promise<Application> {
    if (this.application) return this.application;
    if (this.initialization) return this.initialization;
    const normalized = normalizeSurface(surface);
    const application = new Application();
    this.initialization = application.init({
      antialias: false,
      backgroundAlpha: 0,
      autoStart: false,
      preference: "webgl",
      eventMode: "none",
      eventFeatures: {
        move: false,
        globalMove: false,
        click: false,
        wheel: false
      },
      width: normalized.width,
      height: normalized.height,
      resolution: normalized.resolution,
      autoDensity: true
    }).then(() => {
      application.renderer.events.setTargetElement(null as unknown as HTMLElement);
      application.canvas.setAttribute("aria-hidden", "true");
      application.canvas.setAttribute("tabindex", "-1");
      application.canvas.addEventListener("webglcontextlost", this.onContextLost);
      this.application = application;
      this.initialization = null;
      return application;
    }).catch((error) => {
      this.initialization = null;
      try {
        application.destroy(
          { removeView: true },
          { children: true, texture: true, textureSource: true, context: true }
        );
      } catch {
        
      }
      throw error;
    });
    return this.initialization;
  }

  private readonly onContextLost = (event: Event): void => {
    event.preventDefault();
    if (this.resetting) return;
    this.resetting = true;
    const application = this.application;
    const activeOwner = this.activeOwner;
    const clients = [...this.clients];
    this.activeOwner = null;
    this.application = null;
    this.initialization = null;
    for (const [owner, client] of clients) {
      try {
        client.callbacks.onContextInvalidated(owner === activeOwner);
      } catch {
        
      }
    }
    this.clients.clear();
    this.destroyDetachedApplication(application);
    this.resetting = false;
  };

  private destroyApplication(): void {
    const application = this.application;
    this.application = null;
    this.initialization = null;
    this.activeOwner = null;
    this.destroyDetachedApplication(application);
  }

  private destroyApplicationIfUnused(): void {
    if (this.resetting || this.clients.size > 0 || !this.application) return;
    this.destroyApplication();
  }

  private destroyDetachedApplication(application: Application | null): void {
    if (!application) return;
    application.canvas.removeEventListener("webglcontextlost", this.onContextLost);
    application.canvas.remove();
    try {
      application.destroy(
        { removeView: true },
        { children: true, texture: true, textureSource: true, context: true }
      );
    } catch {
      
    }
  }
}

const sharedMapApplicationRuntime = new SharedMapApplicationRuntime();

function isVisibleHost(host: HTMLElement): boolean {
  return host.isConnected && host.clientWidth > 0 && host.clientHeight > 0;
}

export function acquireSharedMapApplication(
  owner: symbol,
  host: HTMLElement,
  surface: SharedMapSurface,
  callbacks: SharedMapApplicationCallbacks
): Promise<Application> {
  return sharedMapApplicationRuntime.acquire(owner, host, surface, callbacks);
}

export function deactivateSharedMapApplication(owner: symbol): void {
  sharedMapApplicationRuntime.deactivate(owner);
}

export function releaseSharedMapApplication(owner: symbol): void {
  sharedMapApplicationRuntime.release(owner);
}

export function isSharedMapApplicationOwner(owner: symbol): boolean {
  return sharedMapApplicationRuntime.isActiveOwner(owner);
}

function normalizeSurface(surface: SharedMapSurface): SharedMapSurface {
  return {
    width: Number.isFinite(surface.width) ? Math.max(1, Math.round(surface.width)) : 1,
    height: Number.isFinite(surface.height) ? Math.max(1, Math.round(surface.height)) : 1,
    resolution: Number.isFinite(surface.resolution) ? Math.max(1, surface.resolution) : 1
  };
}
