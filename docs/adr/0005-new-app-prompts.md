# 5. New apps are noticed after their first connection, not before it

A firewall that asks before a program's first connection needs a driver in the
Windows kernel. Hüter has none: a driver has to be signed at a cost, and a flaw in
it harms the whole PC. Windows can log connections through its audit policy, but
that means changing a security setting, and it only tells afterwards too.

**Decision.** While the app is open, it reads Windows' list of connections every 20
seconds and tells the person about a program it hasn't seen before. The person can
keep it or block it. Blocking makes a rule in Windows' own firewall.

**What follows.**

- The first connection has already been made when the question comes. The screen
  says so.
- A program that connects for less than 20 seconds can be missed.
- Programs that are already there on the first look aren't news.
- It needs no administrator rights until the person blocks something.
- Hüter only changes rules in its own group, whose names carry its own key.
