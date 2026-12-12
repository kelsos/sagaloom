import { ref, type Ref } from 'vue';
import { caretTop } from '../lib/caret';
import { wc } from '../lib/text';

/** The textarea's current selection, tracked as the user selects. */
export function useEditorSelection(el: Ref<HTMLTextAreaElement | undefined>) {
  const words = ref(0);
  /** The selected text, for actions on short selections (adding a name to the bible). */
  const text = ref('');

  function update() {
    const e = el.value;
    text.value = e ? e.value.slice(e.selectionStart, e.selectionEnd) : '';
    words.value = wc(text.value);
  }

  /** Selection offsets and text right now. */
  function read() {
    const e = el.value!;
    return { start: e.selectionStart, end: e.selectionEnd, text: e.value.slice(e.selectionStart, e.selectionEnd) };
  }

  /** Bring a place in the text into view, a third of the way down (the page scrolls, not the textarea). */
  function reveal(at: number, behavior: ScrollBehavior = 'smooth') {
    const e = el.value;
    const scroller = e?.closest('.overflow-auto');
    if (!e || !scroller) return;
    const y = e.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop + caretTop(e, at);
    scroller.scrollTo({ top: Math.max(0, y - scroller.clientHeight / 3), behavior });
  }

  /** Select a passage and bring it into view. */
  function select(start: number, end: number) {
    const e = el.value;
    if (!e) return;
    e.focus({ preventScroll: true });
    e.setSelectionRange(start, end);
    update();
    reveal(start);
  }

  const listeners = { select: update, keyup: update, mouseup: update, input: update };
  return { words, text, update, read, select, reveal, listeners };
}
