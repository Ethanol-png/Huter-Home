import '@huter/design-system/tokens.css';
import '@huter/design-system/base.css';

import { mount } from 'svelte';

import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });
