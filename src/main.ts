import { createPinia } from 'pinia';
import { createApp } from 'vue';
import App from './App.vue';
import { router } from './router';
import { useApp } from './stores/app';
import '@fontsource-variable/inter/opsz.css';
import '@fontsource-variable/source-serif-4/opsz.css';
import '@fontsource-variable/source-serif-4/opsz-italic.css';
import './style.css';
import { addUpright, checkSlant } from './lib/upright';

addUpright();
void checkSlant();
const app = createApp(App).use(createPinia());
// Settings, the catalog and the model list are needed by every view.
void useApp()
  .boot()
  .finally(() => app.use(router).mount('#app'));
