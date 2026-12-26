import '@huter/design-system/fonts.css';
import '@huter/design-system/tokens.css';
import '@huter/design-system/base.css';
import './motion.css';

import { mount } from 'svelte';

import App from './App.svelte';
import { applyTheme, savedTheme } from './lib/theme';

applyTheme(savedTheme());
mount(App, { target: document.body });
