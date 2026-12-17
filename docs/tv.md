# On the TV

Bind the TV once; root's password is asked for and kept with it:

```sh
make tv-add TV=<ip>              # [TV_NAME=tv] [TV_USER=root] [TV_PORT=22]; it ends with a test login
make tv-info                     # every TV target uses the bound TV from now on
```

The binding is an ares-setup-device profile in this project's own Docker volume, `webocu-dvd-home`,
which only the TV targets mount. `make tv-list` shows the bound TVs without their passwords;
`make tv-remove [TV_NAME=…]` forgets one, and `make purge` removes the volume. `TV=<ip>` with
`TV_PASS=…` works without a binding; the password goes to sshpass through the environment.

`tv-fixtures`, `tv-info`, `tv-log` and `tv-state` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-add TV=<ip>`, `make tv-list`, `make tv-remove` | the bound TV (see above) |
| `make tv-info` | read only: firmware, fonts, libraries, jail, the app manager's config |
| `make tv-state` | read only: the foreground app, the power state, the app's memory |
| `make tv-log` | read only: the app's log, the watcher's and its `state.json` |
| `make deploy` | builds, installs and launches the ipk |
| `make tv-launch`, `make tv-close`, `make tv-install`, `make tv-uninstall` | the app on the TV |
| `make tv-shot`, `make tv-key K=DOWN` | a screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

By hand, as root on the TV (`APP=/media/developer/apps/usr/palm/applications/webocu.dvd`):

```sh
sh $APP/scripts/dvd.sh status          # ok watch=on|off boot=on|off
sh $APP/scripts/dvd.sh watch on|off
sh $APP/scripts/dvd.sh boot on|off
sh $APP/scripts/dvd.sh eject | close
```
