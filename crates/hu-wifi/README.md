# hu-wifi

One check: is the Wi-Fi this PC uses well protected?

`WifiCheck::default()` reads it from Windows' connection profile. That needs no
location permission, because it asks how the PC joined and not which network it is.
Protection is only changed on the router, so the check explains and offers no fix.
A connection that Windows can't describe is `Unknown`.

How strong the signal is and which channel is quieter is in `hu-netscan`.
