# Lock a folder

## Set it up

1. In Hüter Home, open **Drive & backups** and press **Lock a folder**.
2. Pick the folder, type a password and set up your authenticator app.
3. Print or write down the recovery card and keep it away from the PC.
4. Press **Lock the folder**.

The folder is gone, and beside where it was are `HUTERLOCK` and a folder ending in
`.huterlock`, which holds the encrypted files. Don't change anything in that one.

## Use it

Start `HUTERLOCK`, type your password and the 6-digit code, and the folder is
back. When you're done, press **Lock folder**.

While it is unlocked, anyone at the PC can read it. It doesn't lock by itself.

## Good to know

- On another PC, the first unlock needs the setup key from the recovery card.
- Lose the password and the recovery code, and nobody can bring the files back.
- To stop using it, unlock the folder, then delete the `.huterlock` folder and
  `HUTERLOCK`.
- Locking doesn't wipe the disk, and a sync app may keep old versions of the
  unlocked files.
