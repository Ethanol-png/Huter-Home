import { DEFAULTS } from '../lib/settings.ts';
import { answer } from './answers.ts';
import { watchNavigation } from './navigation.ts';
import { applySettings } from './rules.ts';

// Event listeners have to be registered while the script first runs, so that the browser can
// wake the background up for them.
watchNavigation();

chrome.runtime.onMessage.addListener((request, sender, reply) => {
  if (sender.id !== chrome.runtime.id) return false;
  answer(request, sender).then(reply, (error: unknown) => {
    console.error('Hüter Guard could not answer', request?.type, error);
    reply(null);
  });
  return true;
});

chrome.runtime.onInstalled.addListener(({ reason }) => {
  void applySettings();
  if (reason === 'install') void chrome.tabs.create({ url: chrome.runtime.getURL('options.html?welcome') });
});
chrome.runtime.onStartup.addListener(() => void applySettings());

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === 'local' && Object.keys(changes).some((key) => key in DEFAULTS)) void applySettings();
});
