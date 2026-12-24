# hu-watch

Notices what changes on this PC: startup items, administrators, remote-control
and spying tools, camera and microphone use, new USB drives, password guessing
over the network, a program that keeps the processor busy, and downloads.

- It only reads. It needs no driver and can't stop a program before it runs.
  Microsoft Defender does that.
- `look` reads once, `Watcher::compare` says what is new. What was there on the
  first look is normal. What can't be read is never taken for gone.
- At most one pop-up a day, unless something is urgent. Everything else waits in
  the timeline. `Watcher::event` is the only place that decides this.
- While a game, a full screen or a presentation runs, only urgent things pop up,
  and the day's pop-up is kept for later.
- `settings` says when a protection that was on is now off, from the results of
  the security checks. It never switches anything back.
- `tools.toml` lists the tools. A name may only go in if no other common program
  uses it.
- The failed sign-ins can only be read by an administrator, so the app asks the
  Hüter service for them. It answers with times and source addresses only.
  Without the service they stay unread.
