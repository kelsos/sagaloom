/**
 * Dialogs open on top of one another (a confirm over the history, say).
 * Each joins this stack while it's open, and only the topmost answers
 * Escape, so one press closes one dialog.
 */
const stack: symbol[] = [];

export function joinLayers() {
  const me = Symbol('layer');
  stack.push(me);
  return {
    isTop: () => stack.at(-1) === me,
    leave: () => {
      const at = stack.indexOf(me);
      if (at >= 0) stack.splice(at, 1);
    },
  };
}
