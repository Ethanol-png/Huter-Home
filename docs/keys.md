# Keys

**No key exists yet.** Until the maintainer makes one, Hüter refuses every
update. That is on purpose.

| Key | Signs | Kept |
| --- | --- | --- |
| Release key | App releases | Offline, by the maintainer only |
| Rule key | Daily rule bundles | In the build service, so it is easier to steal |

They are separate so that a stolen rule key can't sign a program. A manifest also
says which of the two it is for.

## The router package key

A build of the app can only set up a new router if it ships the router package
in its `router/` folder, with the public key (`hueter.pem`) that verifies it. No
such key exists yet, so released builds have no package and can only manage a
router that is set up already. `router/build-packages.sh` builds and signs the
package with a key the maintainer keeps, like the release key. The key in CI is
made for each test run and must never ship.

## Make the release key

Do this on a computer you trust, ideally disconnected from the internet. You need
[minisign](https://jedisct1.github.io/minisign/) 2 or newer, which makes
post-quantum SLH-DSA keys by default.

1. Run `minisign -G -p hueter-release.pub -s hueter-release.key` and choose a
   long password.
2. Copy `hueter-release.key` to two USB sticks and keep them in different places.
   Delete it from the computer.
3. Write the password down and keep it apart from the sticks.
4. Send only the **public** key, the second line of `hueter-release.pub`, in a
   pull request that adds it here and to the app.

Never put the secret key or its password in this repository, an issue, a chat, or
the settings of GitHub.

## If a key is lost or stolen

`TrustedKeys` accepts more than one key. A release signed with the old key adds
the new one; a later release removes the old one. If the key was stolen, publish
a security advisory first and ask people to download the next version by hand.
