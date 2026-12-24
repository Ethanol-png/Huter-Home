// Made-up events for looking at the screen in a browser. The app never loads
// this file.
import type { EventView } from '../bindings/watch/EventView';
import type { WatchView } from '../bindings/watch/WatchView';
import type { WatchApi } from './api';

const event = (at: string, level: EventView['level'], kind: string, title: string, means: string): EventView => ({
  at,
  level,
  kind,
  title,
  means,
  about: `${kind}:${title}`,
});

let view: WatchView = {
  on: true,
  start_with_windows: false,
  muted: 0,
  events: [
    event(
      '2026-12-21T18:04:00Z',
      'urgent',
      'watch.remote-tool.new',
      'AnyDesk can let someone else control this PC',
      'It is an honest tool for helping from afar. Scammers also use it.',
    ),
    event(
      '2026-12-21T09:30:00Z',
      'notice',
      'watch.camera.new',
      'Chat.exe used the camera for the first time',
      'All is well if you just made a video call or took a picture with it.',
    ),
    event(
      '2026-12-21T07:15:00Z',
      'notice',
      'watch.setting.changed',
      'SmartScreen was on and is now off',
      'If you changed this yourself, all is well. If not, look at it on the Protect screen. Hüter has not switched anything back.',
    ),
    {
      ...event(
        '2026-12-20T21:00:00Z',
        'notice',
        'watch.stick.new',
        'New USB drive: PHOTOS',
        'Drives from other people can carry unwanted programs. Nothing on it starts by itself.',
      ),
      about: 'stick:1A2B3C4D',
    },
    event('2026-12-20T20:12:00Z', 'record', 'watch.startup.new', 'Music now starts with Windows', 'Many apps set this up when they are installed.'),
  ],
};

export const sampleWatcher: WatchApi = {
  view: async () => view,
  switch: async (on) => (view = { ...view, on }),
  startWithWindows: async (on) => (view = { ...view, start_with_windows: on }),
  mute: async (about) =>
    (view = {
      ...view,
      muted: about === null ? 0 : view.muted + 1,
    }),
  forget: async () => (view = { ...view, events: [] }),
};
