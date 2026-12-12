// Changes the app makes to the open chapter, made the way typing makes them
// so Ctrl+Z takes them back (and Ctrl+Shift+Z puts them in again) with the
// rest of what was typed. Setting the textarea's value instead would leave
// them outside the browser's undo history.

/** Replace `[start, end)` of the editor's text with `text`. False when the editor isn't there or the engine won't, so the caller sets the text itself. */
export function editInPlace(el: HTMLTextAreaElement | undefined, start: number, end: number, text: string): boolean {
  if (!el?.isConnected) return false;
  el.focus({ preventScroll: true });
  el.setSelectionRange(start, end);
  try {
    return text ? document.execCommand('insertText', false, text) : start === end || document.execCommand('delete');
  } catch {
    return false;
  }
}
