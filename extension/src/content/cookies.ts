import AutoConsent, { type BackgroundMessage } from '@duckduckgo/autoconsent';
import { ask } from '../lib/messages.ts';

const consent = new AutoConsent((message) => ask('autoconsent', { message }));

chrome.runtime.onMessage.addListener((message: BackgroundMessage) => {
  void consent.receiveMessageCallback(message);
});
