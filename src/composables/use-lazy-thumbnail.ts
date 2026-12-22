import { onBeforeUnmount, onMounted, ref, type Ref } from "vue";

export interface LazyThumbnailState {
  readonly host: Ref<HTMLElement | null>;
  readonly active: Ref<boolean>;
}

export function useLazyThumbnail(rootMargin = "180px"): LazyThumbnailState {
  const host = ref<HTMLElement | null>(null);
  const active = ref(false);
  let observer: IntersectionObserver | null = null;

  onMounted(() => {
    if (!("IntersectionObserver" in window) || !host.value) {
      active.value = true;
      return;
    }
    observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        active.value = true;
        observer?.disconnect();
        observer = null;
      },
      { rootMargin }
    );
    observer.observe(host.value);
  });

  onBeforeUnmount(() => {
    observer?.disconnect();
    observer = null;
  });

  return { host, active };
}
