# hu-windows-update

Windows' own updates and drivers: what Windows Update offers this PC, and
installing the ones the person picked, through Windows Update's own API.

- The update source is the one the PC is already set to.
- Nothing is installed while updates are paused or managed by an organisation.
- New versions of Windows, updates with a licence to accept and updates whose
  installer asks questions are left to Windows Update. No licence is ever
  accepted for the person.
- Drivers come from Windows Update only. They have their own action, which asks
  an administrator every time, and are never ticked for the person.
- The service looks the update up again and applies these rules itself before it
  installs anything.
- The PC is never restarted. An update that needs a restart is reported as such.
- Hüter can't take an update back and never says that it can.

`cargo run -p hu-windows-update --example pending` lists what Windows offers this
PC and changes nothing.
