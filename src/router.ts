import { createRouter, createWebHashHistory, START_LOCATION, type RouteLocationNormalized } from 'vue-router';
import { useApp } from './stores/app';
import { readStored, writeStored } from './composables/useStoredRef';
import { lastPlaceKey, useBook } from './stores/book';

// Hash history works the same from a static server, the Rust server and the
// Tauri webview, with no server-side route config.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'home', component: () => import('./views/HomeView.vue') },
    // A book on its own opens where you left it.
    { path: '/book/:id', redirect: (to) => placeIn(String(to.params.id)) },
    { path: '/book/:id/outline', name: 'outline', component: () => import('./views/OutlineView.vue') },
    { path: '/book/:id/write/:chapter?', name: 'write', component: () => import('./views/WriteView.vue') },
    { path: '/book/:id/read', name: 'read', component: () => import('./views/ReadView.vue') },
    { path: '/book/:id/pages', name: 'pages', component: () => import('./views/PagesView.vue') },
    { path: '/book/:id/bible', name: 'bible', component: () => import('./views/BibleView.vue') },
    { path: '/book/:id/notes', name: 'notes', component: () => import('./views/NotesView.vue') },
    // Index cards are a mode of the outline now; old links land there.
    { path: '/book/:id/cards', redirect: (to) => `/book/${String(to.params.id)}/outline` },
    { path: '/book/:id/export', name: 'export', component: () => import('./views/ExportView.vue') },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
});

const param = (r: RouteLocationNormalized, key: string) => {
  const v = r.params[key];
  return typeof v === 'string' ? v : '';
};

export type BookView = 'outline' | 'write' | 'read' | 'pages' | 'bible' | 'notes' | 'export';

/** A view of a book. */
export const bookRoute = (bookId: string, view: BookView = 'outline') => `/book/${bookId}/${view}`;

/** Where a book was left: the page last open in it, or its outline. */
export const placeIn = (bookId: string) => {
  const kept = readStored(lastPlaceKey(bookId));
  return kept?.startsWith(`/book/${bookId}/`) ? kept : bookRoute(bookId);
};

/** A book, opened where it was left. */
export const resumeRoute = (bookId: string) => `/book/${bookId}`;

/** The editor on a chapter (or, without one, the last chapter open). */
export const writeRoute = (bookId: string, chapterId?: string | null) => `${bookRoute(bookId, 'write')}/${chapterId ?? ''}`;

// The route owns which book is open: it's loaded before the view renders, so
// `await router.push(...)` means the book is ready.
router.beforeEach(async (to, from) => {
  const book = useBook();
  const id = param(to, 'id');
  if (!id) {
    // First load lands on the last book you had open, where you left it.
    const last = book.lastBook();
    if (from === START_LOCATION && to.name === 'home' && last) return placeIn(last);
    await book.close();
    return true;
  }
  try {
    await book.open(id);
  } catch (e) {
    useApp().fail(e);
    book.forgetLastBook();
    return '/';
  }
  // The editor always shows a real chapter.
  if (to.name === 'write' && !book.chapter(param(to, 'chapter'))) {
    const target = book.chapter(book.chapterId) ?? book.chapters[0];
    if (target) return writeRoute(id, target.id);
  }
  return true;
});

// Leaving a chapter (by switching chapters or leaving the editor) is the one
// place the running memory catches up.
router.afterEach((to, from) => {
  const book = useBook();
  const fromChapter = from.name === 'write' ? param(from, 'chapter') : '';
  const toChapter = to.name === 'write' ? param(to, 'chapter') : '';
  if (fromChapter && fromChapter !== toChapter) {
    book.foldOnLeave(fromChapter);
    book.checkOnLeave(fromChapter);
  }
  if (toChapter) book.chapterId = toChapter;
  const id = param(to, 'id');
  if (id) writeStored(lastPlaceKey(id), to.fullPath);
  useApp().drawer = '';
});
