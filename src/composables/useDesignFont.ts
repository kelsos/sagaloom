import { watch, type WatchSource } from 'vue';

// Fonts uploaded to a book are served from it; each is registered with the
// page once, under the family name the page design asks for ("up-<asset>").
const registered = new Set<string>();

/** Register the design's font, when it's an uploaded one, before pages are set in it. */
export function useDesignFont(fontId: WatchSource<string>, assetUrl: (assetId: string) => string) {
  watch(
    fontId,
    (id) => {
      if (!id.startsWith('upload:') || registered.has(id)) return;
      const asset = id.slice('upload:'.length);
      const style = document.createElement('style');
      style.textContent = `@font-face{font-family:'up-${asset}';src:url('${assetUrl(asset)}');font-display:swap}`;
      document.head.appendChild(style);
      registered.add(id);
    },
    { immediate: true },
  );
}
