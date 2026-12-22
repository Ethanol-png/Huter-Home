# hu-drive

Encrypted drives on the command line. It opens the same drives as the app.

```sh
hu-drive types                       # the encryption types and ciphers
hu-drive drives                      # USB drives that are plugged in
hu-drive create E:\ --name "Papers" --type password-authenticator
hu-drive add E:\ C:\Users\me\Documents\Tax
hu-drive ls E:\
hu-drive get E:\ Tax --to C:\Users\me\Desktop
hu-drive check E:\
```

It asks for passwords and codes. When its input isn't a terminal it reads one
answer per line, for scripts. `hu-drive help <command>` lists the options.
