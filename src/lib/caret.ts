// Where a textarea's caret sits, in pixels from the textarea's top: a hidden
// copy styled the same, with the text up to the caret, then a marker.

const COPIED = [
  'boxSizing',
  'width',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'borderTopWidth',
  'borderLeftWidth',
  'fontFamily',
  'fontSize',
  'fontWeight',
  'fontStyle',
  'letterSpacing',
  'lineHeight',
  'textTransform',
  'wordSpacing',
  'tabSize',
] as const;

/** Where the caret is, or where it would be at `at`. */
export function caretTop(el: HTMLTextAreaElement, at = el.selectionEnd): number {
  return caretAt(el, at).top;
}

/** Where the caret is, or would be at `at`: its line's top, and how far along the line. */
export function caretAt(el: HTMLTextAreaElement, at = el.selectionEnd): { top: number; left: number } {
  const copy = document.createElement('div');
  const style = getComputedStyle(el);
  for (const k of COPIED) copy.style[k] = style[k];
  Object.assign(copy.style, {
    position: 'absolute',
    visibility: 'hidden',
    top: '0',
    left: '-9999px',
    whiteSpace: 'pre-wrap',
    overflowWrap: 'break-word',
  });
  copy.textContent = el.value.slice(0, at);
  const marker = document.createElement('span');
  marker.textContent = '​';
  copy.append(marker);
  document.body.append(copy);
  const place = { top: marker.offsetTop, left: marker.offsetLeft };
  copy.remove();
  return place;
}
