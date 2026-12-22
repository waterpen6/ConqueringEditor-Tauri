export interface PreviewImageLease {
  readonly url: string;
  readonly ready: Promise<void> | null;
  release(): void;
}

 
export class DecodedPreviewImage {
  private image: HTMLImageElement | null = null;
  private url: string | null = null;
  private pending: Promise<void> | null = null;
  private users = 0;
  private cached = true;
  decodedBytes = 0;

  constructor(private readonly buffer: ArrayBuffer, private readonly mimeType: string) {}

  prepare(): Promise<void> | null {
    if (this.url) return this.pending;
    const url = URL.createObjectURL(new Blob([this.buffer], { type: this.mimeType }));
    const image = new Image();
    this.url = url;
    this.image = image;
    image.src = url;
    this.pending = image.decode().then(() => {
      if (this.image !== image) return;
      this.decodedBytes = image.naturalWidth * image.naturalHeight * 4;
      this.pending = null;
    }, (error: unknown) => {
      if (this.image === image) this.clear();
      throw error;
    });
    return this.pending;
  }

  acquire(): PreviewImageLease {
    const ready = this.prepare();
    this.users += 1;
    let released = false;
    return {
      url: this.url!, ready,
      release: () => {
        if (released) return;
        released = true;
        this.users -= 1;
        if (!this.cached && this.users === 0) this.clear();
      }
    };
  }

  releaseCache(): void {
    this.cached = false;
    if (this.users === 0) this.clear();
  }

  private clear(): void {
    if (this.url) URL.revokeObjectURL(this.url);
    this.url = null;
    this.image = null;
    this.pending = null;
  }
}
