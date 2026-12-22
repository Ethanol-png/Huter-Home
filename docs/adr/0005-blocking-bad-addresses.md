# 5. Bad addresses are blocked with OpenWrt's own firewall

The first plan was to use banIP, an OpenWrt package that loads many public
blocklists. It has to be installed separately, asks for at least 256 MB of
memory, and each of its lists has its own terms.

**Decision.** The Hüter package fills two sets of the normal firewall with one
list, Spamhaus DROP. Its terms allow any use, ask for credit, and ask for no
more than one download a day.

**What follows.**

- Nothing extra to install, and it runs on small routers.
- It blocks networks that are run by criminals. It does not know every dangerous
  address, and the app must not say it does.
- The list comes from outside. Every line is checked, home and local addresses,
  the way to the internet and the name servers are never loaded, a broken or
  much shorter list is refused, and the last good one stays.
- Traffic from and to the listed networks is stopped, for every device and for
  the router itself. The person can name exceptions.
- banIP stays possible later, for larger routers that want more lists.
