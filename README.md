# tycoon-io

[![CI](https://github.com/bojackduy/tycoon-io/actions/workflows/ci.yml/badge.svg)](https://github.com/bojackduy/tycoon-io/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/tycoon-io)](https://crates.io/crates/tycoon-io)
[![npm](https://img.shields.io/npm/v/@bojackduy/tycoon-io?label=npm)](https://www.npmjs.com/package/@bojackduy/tycoon-io)

**Website:** [bojackduy.github.io/tycoon-io](https://bojackduy.github.io/tycoon-io/)

A property-trading board game in your terminal, drawn in pixel art: the classic Atlantic City board with Vietnamese *Cờ tỉ phú* table rules. Play with **2–6 people or bots** on one computer or **online**, with the mouse as the main control: drag your pawn around the board, hover a square to read its deed, and click the turn buttons to play. The interface is in English by default and in Vietnamese with one key (`G`).

## Install

```sh
npm install -g @bojackduy/tycoon-io   # then run: tycoon-io
cargo install tycoon-io               # or build it with Rust
```

Or download a binary for Linux (x86_64, arm64), macOS (Intel, Apple silicon) or Windows from the [releases](https://github.com/bojackduy/tycoon-io/releases). Building on Linux needs the ALSA headers for sound: `sudo apt install libasound2-dev pkg-config`.

Use a truecolor terminal with mouse reporting (Ghostty, kitty, WezTerm, iTerm2, Windows Terminal, tmux). From **132×46** the game opens as a tabletop: player cards across the top and a board that fills the screen, with every pawn standing at full size in front of its square. Smaller terminals get the compact layout down to 80×24. Everything is drawn with half blocks (`▀`), so no special font is needed. The game saves after each action to `tycoon-io.save.json` in the working directory; use `tycoon-io --save other-game.json` for a separate game.

![The tabletop: player cards, a full-size board with houses and hotels, every pawn standing in the ring, dice, actions and the journal in the middle](assets/terminal-board.png)

## Title menu

The game opens on a title screen: the TYCOON logo in the colour-group colours with a light sweeping across it, a tagline that types itself, the six pawns hopping, and a menu whose entries slide in. **Continue**, **New game**, **Host online game**, **Join online game**, **Settings** (language, sound, volume, animations) and **Rules**. `Esc` in a game brings the menu back.

![The title screen](assets/terminal-title.png)

## Table rules

**New game** sets the seats and the table rules. The rules are saved and reused for the next game.

| Rule | Default | What it does |
| --- | --- | --- |
| Land on your own street to upgrade it | On | The Vietnamese *Cờ tỉ phú* rule: land on a street you own and you are offered one house (or the hotel), whether or not you own the whole colour set. This is the only way to build unless the next rule is on |
| Full colour set: build from anywhere | Off | The classic rule: with a whole set, build evenly from anywhere at any point of your turn |
| Free Parking jackpot | Off | Taxes, jail fines and card fees go into a pot; landing on Free Parking takes it |
| Land exactly on GO for double salary | Off | $400 instead of $200 |
| Skip an unowned square without an auction | On | Landing on an unowned square offers **Buy**, **Skip** (it stays with the bank) and **Put up for auction**. Classic rules leave only buying or an auction |
| Passing in an auction leaves it | On | **Pass and leave the auction** takes you out of that auction for good; the others carry on without asking you again. Classic rules ask again after every new bid |
| Starting cash | $1,500 | $1,000 to $3,000 |

You can mortgage, and sell buildings, at any point of your own turn, not only when you are in debt: click one of your squares and use **Mortgage** or **Sell house** on its deed, or open **▣ Property**. Both ask first, saying what you get and what it costs you (rent lost, the price to unmortgage). A developed square can also be sold whole — land and buildings together — back to the bank for its mortgage value plus half the building costs, the total selling piece by piece would reach; the bare land goes back on the market for the next player to buy or bid for. When you cannot afford a square or an upgrade, the turn offers **Mortgage to raise $…** directly. Long lines are shortened from the name, never from the amount.

![Rules in the New game form](assets/terminal-rules.png)
![Landing on your own street offers an upgrade](assets/terminal-upgrade.png)
![Selling a house asks first](assets/terminal-confirm.png)

## Pop-ups and sound

Every event worth a cheer or a groan pops over the board once the pawn has landed: rent, taxes, fines, pay day, bonuses, the jackpot, buying, building, jail, doubles, bankruptcy and the winner. Good news bursts out with confetti; bad news shakes. Chance and Community Chest cards flip over before you read them, and wait for you to click **Do what it says**. Click a pop-up or press `Esc` to dismiss it.

Each event also plays a short sound, synthesized when the game starts (no audio files): dice tumbling, steps, coins, a cash register, a sad trombone for tax, a jail clank, a fanfare for the winner. Turn sound off or set the volume in **Settings**, or start with `--mute`.

![A Chance card](assets/terminal-chance.png)
![Paying rent](assets/terminal-rent.png)

## Online play

One player hosts a room; it runs inside their game as a WebSocket server on port 7878 (or a free port). The others join with the address the host sends them.

1. **Host online game** opens the room at once; you do not set up seats beforehand.
2. Send a friend an address from the room screen: the LAN address (`192.168.x.x:7878`) on the same network, or, over the Internet, start a tunnel and send the `https://…` address it prints:
   ```sh
   cloudflared tunnel --url http://localhost:7878
   # or
   ngrok http 7878
   ```
3. Friends choose **Join online game** and paste the address. Everyone who joins gets a seat and sets their own name (**✎ Rename** or `N`) and token (**‹ Token ›** or `←`/`→`); the name is remembered for next time.
4. The host can add or remove bots (**+ Bot** / **− Bot**) and presses **Start the game** once there are at least two players.

The host's game is the only true state: every window sends its actions and receives the whole state back after each change, as compact binary frames (bincode). Each action carries a number, so a double click or a resend after a dropped connection counts once. A player who drops keeps their seat: the game reconnects on its own, and a game restarted with the same address takes the same seat back. After three minutes away, a bot plays the seat until they return. Online games do not replace your local save.

### Play in the browser

The same engine runs in the browser — no install, at <https://bojackduy.github.io/tycoon-io/play.html>:

- **On this device:** create a game right on the page, choose 2–6 seats and mark each one human or bot, adjust the table rules, and play. Everyone shares the screen; your game is saved in the tab.
- **Join online room:** paste a host's tunnel address and take a seat in their room — the same game as the terminal players, with lobby, bots and trades.

The browser UI is deliberately roomier than the terminal: the turn card names the player, the square and the price, and every choice carries its consequence ("Buy $60 · $1,440 left", "Skip · stays unowned", "Bid from $10…"). The handy parts of that — consequence lines under the turn buttons and plain "waiting for X" headings — also landed in the terminal turn card.

Nothing extra for the host to run: tunnel the room port exactly as step 2 above says, and send browser players the same address. (`tycoon-io --web-bridge --room 127.0.0.1:7878` on port 7879 remains available as a separate bridge process that serves a streamed terminal instead, for older hosts.) Share the tunnel address only with your players.

![The online room](assets/terminal-lobby.png)
![A guest's window during an online game](assets/terminal-online.png)

## Pixel art, not letters

Each terminal cell holds two pixels: `▀` takes the top pixel as its colour and the bottom one as its background. That is how the pieces are drawn:

![The six pawns: top hat, car, ship, boot, dog, thimble](assets/terminal-pawns.png)

- **Pawns** are 10 × 10 sprites with an outline, light and shade in the token's colour. **Every player** stands at full size in the ring just inside the squares, in front of the square they are on, on a base in their colour; players sharing a square fan out. The player to move glows and breathes. Each square's colour band also carries one dot per pawn on it.
- **Squares** follow a printed board: the top and bottom rows are deep, with 8 × 8 art — a house in the group colour, then one to four green houses with roofs, windows and doors, or a red hotel; trains, bulb, water drop, cards, chest, coin, bars, the GO arrow. Prices, rents and the owner's chip sit underneath.
- **Dice** are 14 × 14 with pips, a lit edge and a 3D lip. On a roll they are **thrown from the roller's card**: they fly over the top row of squares turning on their corners, bounce three times on the table with their shadows following, and slide into the tray in a second and a half. `Enter` lands them at once.

![Dice thrown from the player's card, spinning, bouncing and settling in the tray](assets/terminal-throw.png)

- **Moves** are animated square by square at about a quarter of a second per square: the pawn lifts off, arcs and settles. A trip to jail is one long arc. Rent and other payments wait until the pawn has landed.

![The top hat hopping along the bottom row](assets/terminal-walk.png)

## Information you can see change

- Cash **rolls** to its new value; every payment pops a `+$200` or `−$50` chip that flashes and fades, on the roster and under the big portrait.
- Player cards show each figure, rolling cash, where they stand (or `▥ trong tù`), a wealth bar against the richest player, and one coloured chip per deed (`□` when mortgaged).
- The journal marks each line by kind (`●` dice, `$` money, `▣` deeds, `⌂` building, `?` cards, `▥` jail, `⇄` trades, `✖` bankruptcy). New lines slide in and glow in their colour; the banner in the middle types the latest event.
- Hover a square and the middle of the board turns into its printed deed: large art, price, mortgage value, owner and buildings, and a bar chart of rent at every level with the level in force in gold. Click to pin it (`✕` or `Esc` unpins); the deed's actions (build, sell, mortgage…) are buttons on the card.

![Hovering a square shows its deed in the middle of the board](assets/terminal-hover.png)

## The turn card

Under the dice, a card framed in the colour of the player to move holds the turn: what is being decided in its top edge, the choices as large numbered buttons (the selected one glows gold), and **▣ Property** with a build hint in its bottom edge. While dice roll, a pawn walks or a bot thinks, the card says so instead.

## Mouse first

| Do this | What happens |
| --- | --- |
| Click a button under the dice | Rolls, buys, auctions, pays bail, reads a card, ends the turn. Buttons light up under the pointer |
| **Grab your pawn** (the big one or the one on the square) and drag it along the lit route | It lifts off, follows the pointer and lands where you release on a lit square. Releasing elsewhere spends no steps |
| Click a square | Pins its deed in the middle of the board |
| Click an action on the deed | Build, sell, mortgage, redeem, or liquidate the group |
| Click a player card | Opens that player's assets |
| **−10 / −1 / +1 / +10 / Đặt giá** | Sets and sends an auction bid |
| **− Seat / + Seat / Human/Bot / Rename / Start** | Builds a new game; click a rule to switch it |
| A pop-up | Dismisses it (a card's **Do what it says** plays the card) |
| Footer words | Menu, new game, property, trade, log, squares, rules, settings, language, quit |

![Dragging the pawn along the route](assets/terminal-drag.png)

`F` (or **Settings → Animations**) turns animation off (counters jump, pawns teleport, dice show at once) and `Esc` finishes a roll in progress. [Compact map at 80×24](assets/terminal-compact.png) · [Moving](assets/terminal-moving.png)

## Keyboard fallback

Every mouse action has a key. Text fields still need the keyboard.

| Key | Action |
| --- | --- |
| `Enter`, `↑` / `↓`, `1`–`9` | Confirm, move between, or pick by number the turn's buttons |
| `Enter` while something animates | Lands the dice, finishes the walk, or closes the pop-up; the next `Enter` acts |
| `Space` | After a roll, advance one space. The first action, **Đi hết số bước**, moves all remaining steps |
| `←` / `→`, `I`, `B` | Browse the board, open a deed, or list all 40 squares |
| `M`, `T`, `L` | Manage assets, propose a trade, or open the turn log |
| `N` | Set up a new game; choose seats, names, humans/bots, tokens and rules |
| `O`, `G` | Settings; switch between English and Vietnamese |
| `F`, `?`, `Esc`, `Q` | Toggle animation, help, back (or the title menu), and quit |

Command-line options: `--save PATH`, `--lang en|vi`, `--mute`, `--no-menu` (skip the title screen), `--version` and `--help`.

## Bring an existing browser game

From the old game's browser console, copy `localStorage.getItem("monopoly-atlantic-v1")` to a plain JSON file. Then import it into a new save path:

```sh
tycoon-io --import-web browser-game.json --save imported-game.json
tycoon-io --save imported-game.json
```

The import keeps your seats, balances, ownership, decks, journal, and any decision already in progress. It refuses to overwrite an existing save. The original browser game is still available through `index.html`. An imported game keeps the classic rules of the browser version.

## Development

The terminal entry point is [`src/main.rs`](src/main.rs). Rules and bot decisions live in [`src/game.rs`](src/game.rs) and [`src/game/`](src/game/); the Ratatui views live in [`src/ui/`](src/ui/), with the half-block renderer in [`src/ui/pixel.rs`](src/ui/pixel.rs) and the sprites in [`src/ui/art.rs`](src/ui/art.rs); animation state and pop-ups are in [`src/app/fx.rs`](src/app/fx.rs) and [`src/ui/popup.rs`](src/ui/popup.rs), the title menu in [`src/ui/title.rs`](src/ui/title.rs), sound in [`src/audio.rs`](src/audio.rs), and pointer handling in [`src/app/pointer.rs`](src/app/pointer.rs). Online play is in [`src/net/`](src/net/): the room logic in [`room.rs`](src/net/room.rs), the WebSocket server and client, and the window's side in [`src/app/online.rs`](src/app/online.rs). The browser bridge (PTY guests for the play page, relay for terminal guests) is [`src/web.rs`](src/web.rs), with the page itself in [`site/play.html`](site/play.html).

```sh
cargo run --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
node --test rules.test.cjs
```

### Releasing

`scripts/release.sh 0.1.1` sets the version in `Cargo.toml`, commits, tags `v0.1.1` and pushes. The [Release workflow](.github/workflows/release.yml) then builds the five binaries, creates the GitHub release with checksums and the commit log, and publishes the crate and the npm package `@bojackduy/tycoon-io`. Run the workflow by hand on a branch to rehearse: everything is built and packaged and nothing is published.

Publishing uses trusted publishing (OIDC), so the repository holds no tokens. crates.io and npm can only trust a workflow for a package that already exists, so the **first** version is published by hand, once:

1. Push the tag (`scripts/release.sh 0.1.0`, or `git tag v0.1.0 && git push origin v0.1.0` when `Cargo.toml` is already at that version). The workflow creates the GitHub release; the crate and npm jobs fail because neither registry knows the package yet.
2. crates.io: `cargo login`, then `cargo publish`. On the crate's settings page, add a trusted publisher: repository `bojackduy/tycoon-io`, workflow `release.yml`, environment `crates-io`. Create the `crates-io` environment in the repository settings.
3. npm: download the five archives from the GitHub release into `dist/`, then `scripts/npm-packages.sh 0.1.0 dist npm-packages`, `npm login`, and `npm publish --access public --provenance=false ./npm-packages/tycoon-io`. On npmjs.com, add a trusted publisher for the package: GitHub Actions, `bojackduy/tycoon-io`, workflow `release.yml`.

From then on a tag publishes everything, and a re-run skips what is already published.
