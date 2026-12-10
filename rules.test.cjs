const assert = require("node:assert/strict");
const { test } = require("node:test");
require("./data.js");
require("./engine.js");
require("./bot.js");

const M = globalThis.Monopoly;
const { board, decks, cards, groups, defaultPlayers } = globalThis.MonopolyData;
const fresh = (phase = "roll", count = 3) => {
  const game = M.createGame(Array.from({ length: count }, (_, id) => ({ name: `P${id}`, bot: true, token: id })));
  game.phase = phase;
  return game;
};
const doAction = (game, type, fields = {}) => assert.equal(M.dispatch(game, { type, ...fields }), true, type);
function roll(game, a, b, type = "roll") {
  assert.equal(M.dispatch(game, { type }, () => [a, b]), true);
}
function own(game, player, ids) {
  for (const id of ids) game.titles[id].owner = player;
}
function drawNext(game, deck, id) {
  game.decks[deck] = [id, ...game.decks[deck].filter((card) => card !== id)];
}

test("classic board, two complete decks, and tied opening rolls", () => {
  assert.equal(board.length, 40);
  assert.equal(board.filter(({ price }) => price).length, 28);
  assert.equal(decks.chance.length, 16);
  assert.equal(decks.chest.length, 16);
  assert.equal(Object.keys(cards).length, 32);
  const g = M.createGame(defaultPlayers);
  const opening = [[4, 5], [3, 4], [3, 6], [1, 1], [3, 3]];
  assert.equal(M.dispatch(g, { type: "start" }, () => opening.shift()), true);
  assert.equal(opening.length, 0);
  assert.equal(g.phase, "roll");
  assert.equal(g.turn, 2);
  assert.deepEqual(g.players.map(({ cash }) => cash), [1500, 1500, 1500]);
});

test("passing GO pays once; three consecutive doubles send a player straight to Jail", () => {
  const g = fresh();
  const player = g.players[0];
  player.pos = 38;
  drawNext(g, "chest", "t-bank");
  roll(g, 1, 1);
  assert.equal(player.pos, 0);
  assert.equal(player.cash, 1700);
  assert.equal(g.phase, "roll");
  roll(g, 1, 1);
  assert.equal(g.phase, "card");
  doAction(g, "card");
  const cash = player.cash;
  roll(g, 6, 6);
  assert.equal(g.phase, "end");
  assert.equal(player.pos, 10);
  assert.equal(player.jail, 0);
  assert.equal(player.cash, cash);
});

test("Jail doubles move once; the third failed roll requires bail and reuses the roll", () => {
  const g = fresh("jail");
  const player = g.players[0];
  Object.assign(player, { pos: 10, jail: 0 });
  own(g, 0, [14, 15]);
  roll(g, 2, 2);
  assert.equal(player.pos, 14);
  assert.equal(player.jail, null);
  assert.equal(g.phase, "end");

  Object.assign(player, { pos: 10, jail: 2, cash: 20 });
  g.phase = "jail";
  roll(g, 2, 3);
  assert.equal(g.phase, "debt");
  assert.equal(player.pos, 10);
  doAction(g, "mortgage", { player: 0, id: 14 });
  doAction(g, "payDebt");
  assert.equal(player.cash, 50);
  assert.equal(player.pos, 15);
  assert.equal(player.jail, null);
  assert.equal(g.phase, "end");
});

test("jail free card is kept out of the draw pile until redeemed", () => {
  const g = fresh("jail");
  const player = g.players[0];
  player.cards = ["c-bail"];
  g.decks.chance = g.decks.chance.filter((id) => id !== "c-bail");
  Object.assign(player, { pos: 10, jail: 1 });
  doAction(g, "jailCard");
  assert.equal(player.jail, null);
  assert.equal(g.phase, "roll");
  assert.equal(g.decks.chance.at(-1), "c-bail");
  own(g, 0, [14]);
  roll(g, 2, 2);
  assert.equal(g.phase, "roll");
});

test("nearest utility uses a fresh tenfold roll and doesn't grant a bonus turn", () => {
  const g = fresh();
  g.players[0].pos = 33;
  drawNext(g, "chance", "c-utility");
  own(g, 1, [12]);
  roll(g, 1, 2);
  doAction(g, "card");
  assert.equal(g.players[0].pos, 12);
  assert.equal(g.players[0].cash, 1700);
  assert.equal(g.phase, "utility");
  roll(g, 4, 4, "utility");
  assert.deepEqual(g.players.map(({ cash }) => cash), [1620, 1580, 1500]);
  assert.equal(g.phase, "end");
});

test("normal utility rent uses four times a fresh roll; nearest railroad costs double", () => {
  const g = fresh();
  own(g, 1, [5, 12, 15]);
  g.players[0].pos = 9;
  roll(g, 1, 2);
  assert.equal(g.phase, "utility");
  roll(g, 5, 1, "utility");
  assert.equal(g.players[0].cash, 1476);
  g.phase = "roll";
  g.players[0].pos = 4;
  drawNext(g, "chance", "c-station-a");
  roll(g, 1, 2);
  doAction(g, "card");
  assert.equal(g.players[0].pos, 15);
  assert.equal(g.players[0].cash, 1376);
});

test("moving back from Chance resolves the second deck and puts cards back exactly once", () => {
  const g = fresh();
  g.players[0].pos = 33;
  drawNext(g, "chance", "c-back");
  drawNext(g, "chest", "t-doctor");
  roll(g, 1, 2);
  doAction(g, "card");
  assert.equal(g.phase, "card");
  assert.equal(g.pending.id, "t-doctor");
  doAction(g, "card");
  assert.equal(g.players[0].pos, 33);
  assert.equal(g.players[0].cash, 1450);
  assert.equal(g.decks.chance.at(-1), "c-back");
  assert.equal(g.decks.chest.at(-1), "t-doctor");
  assert.equal(new Set([...g.decks.chance, ...g.decks.chest]).size, 32);
});

test("refusing a purchase auctions it; a passing player can bid after a new offer", () => {
  const g = fresh();
  roll(g, 1, 2);
  assert.equal(g.phase, "purchase");
  doAction(g, "auction");
  assert.equal(M.actor(g).id, 0);
  assert.equal(M.dispatch(g, { type: "bid", amount: 9 }), false);
  doAction(g, "pass");
  doAction(g, "bid", { amount: 20 });
  doAction(g, "pass");
  assert.equal(M.actor(g).id, 0);
  doAction(g, "bid", { amount: 21 });
  doAction(g, "pass");
  doAction(g, "pass");
  assert.equal(g.titles[3].owner, 0);
  assert.equal(g.players[0].cash, 1479);
  assert.equal(g.phase, "end");
});

test("no bids leave the deed with the bank and don't charge any player", () => {
  const g = fresh();
  roll(g, 2, 3);
  doAction(g, "auction");
  for (let i = 0; i < 3; i++) doAction(g, "pass");
  assert.equal(g.titles[5].owner, null);
  assert.deepEqual(g.players.map(({ cash }) => cash), [1500, 1500, 1500]);
  assert.equal(g.phase, "end");
});

test("even construction/sales, hotel upgrade, and mortgaged titles in a rental set", () => {
  const g = fresh();
  own(g, 0, [1, 3, 5, 15]);
  doAction(g, "mortgage", { player: 0, id: 1 });
  assert.equal(M.rent(g, 1), 0);
  assert.equal(M.rent(g, 3), 8);
  assert.equal(M.dispatch(g, { type: "build", player: 0, id: 3 }), false);
  doAction(g, "mortgage", { player: 0, id: 15 });
  assert.equal(M.rent(g, 5), 50);
  doAction(g, "redeem", { player: 0, id: 1 });
  doAction(g, "build", { player: 0, id: 1 });
  assert.equal(M.dispatch(g, { type: "build", player: 0, id: 1 }), false);
  for (const id of [3, 1, 3, 1, 3, 1, 3, 1]) doAction(g, "build", { player: 0, id });
  assert.equal(M.levels(g, 1), 5);
  assert.equal(M.levels(g, 3), 4);
  assert.deepEqual(M.inventory(g), { house: 28, hotel: 11 });
  assert.equal(M.rent(g, 1), 250);
  assert.equal(M.dispatch(g, { type: "sell", player: 0, id: 3 }), false);
  doAction(g, "sell", { player: 0, id: 1 });
  assert.deepEqual(M.inventory(g), { house: 24, hotel: 12 });
});

test("the bank auctions its last house when it is contested", () => {
  const g = fresh();
  own(g, 0, [1, 3]);
  own(g, 1, [6, 8, 9]);
  for (const group of ["pink", "orange", "red"]) {
    own(g, 2, groups[group].tiles);
  }
  for (const id of [11, 13, 14, 16, 18, 19, 21, 23, 24]) {
    g.titles[id].costs = Array(id === 24 ? 3 : id === 21 || id === 23 ? 2 : 4).fill(100);
  }
  assert.equal(M.inventory(g).house, 1);
  doAction(g, "build", { player: 0, id: 1 });
  assert.equal(g.phase, "auction");
  assert.equal(M.actor(g).id, 1);
  doAction(g, "bid", { amount: 55, target: 6 });
  doAction(g, "pass");
  doAction(g, "pass");
  assert.equal(g.phase, "roll");
  assert.equal(g.players[1].cash, 1445);
  assert.equal(M.levels(g, 6), 1);
  assert.equal(M.inventory(g).house, 0);
});

test("trade rejects improved groups and collects the mortgage fee when a deal is accepted", () => {
  const g = fresh();
  own(g, 0, [1, 3]);
  own(g, 1, [12]);
  g.titles[1].costs = [50];
  const deal = { a: 0, b: 1, left: { cash: 90, titles: [3], cards: [] }, right: { cash: 0, titles: [12], cards: [] } };
  assert.notEqual(M.tradeError(g, deal), "");
  doAction(g, "sell", { player: 0, id: 1 });
  doAction(g, "mortgage", { player: 1, id: 12 });
  doAction(g, "offer", { deal });
  doAction(g, "accept");
  assert.equal(g.phase, "transfer");
  assert.equal(g.titles[12].owner, 0);
  assert.equal(g.titles[3].owner, 1);
  doAction(g, "transferHold");
  assert.equal(g.players[0].cash, 1427);
  assert.equal(g.titles[12].mortgaged, true);
  doAction(g, "redeem", { player: 0, id: 12 });
  assert.equal(g.players[0].cash, 1344);
  assert.equal(g.titles[12].mortgaged, false);
});

test("bankruptcy to a player transfers deeds, cards, and building sale proceeds", () => {
  const g = fresh();
  own(g, 0, [1, 3, 12]);
  own(g, 1, [37, 39]);
  g.titles[1].costs = [50];
  g.titles[12].mortgaged = true;
  g.titles[37].costs = [200];
  g.titles[39].costs = [200];
  g.players[0].cards = ["t-bail"];
  g.decks.chest = g.decks.chest.filter((id) => id !== "t-bail");
  Object.assign(g.players[0], { pos: 34, cash: 20 });
  roll(g, 2, 3);
  assert.equal(g.phase, "debt");
  doAction(g, "bankrupt");
  assert.equal(g.players[0].out, true);
  assert.deepEqual(M.titleIds(g, 1), [1, 3, 12, 37, 39]);
  assert.deepEqual(g.players[1].cards, ["t-bail"]);
  assert.equal(g.titles[1].costs.length, 0);
  assert.equal(g.players[1].cash, 1545);
  assert.equal(g.phase, "transfer");
  doAction(g, "transferPay");
  assert.equal(g.players[1].cash, 1462);
  assert.equal(g.titles[12].mortgaged, false);
  assert.equal(g.turn, 1);
});

test("bankruptcy to the bank clears mortgages and auctions all deeds before the next turn", () => {
  const g = fresh();
  own(g, 0, [1, 3]);
  g.titles[1].mortgaged = true;
  g.players[0].cash = 0;
  roll(g, 1, 3);
  assert.equal(g.phase, "debt");
  doAction(g, "bankrupt");
  assert.equal(g.phase, "auction");
  assert.equal(g.pending.id, 1);
  assert.equal(g.titles[1].mortgaged, false);
  doAction(g, "bid", { amount: 10 });
  doAction(g, "pass");
  assert.equal(g.phase, "auction");
  assert.equal(g.pending.id, 3);
  doAction(g, "pass");
  doAction(g, "pass");
  assert.equal(g.titles[1].owner, 1);
  assert.equal(g.titles[3].owner, null);
  assert.equal(g.turn, 1);
  assert.equal(g.phase, "roll");
});

test("the last solvent player wins; the bank cannot take a second turn after the end", () => {
  const g = fresh("roll", 2);
  g.players[0].cash = 0;
  roll(g, 1, 3);
  doAction(g, "bankrupt");
  assert.equal(g.phase, "won");
  assert.equal(M.actor(g).id, 1);
  assert.equal(M.dispatch(g, { type: "roll" }), false);
  assert.equal(g.queue.length, 0);
});

test("a birthday collection continues after an opponent goes bankrupt", () => {
  const g = fresh();
  g.players[0].pos = 39;
  g.players[1].cash = 5;
  drawNext(g, "chest", "t-birthday");
  roll(g, 1, 2);
  doAction(g, "card");
  assert.equal(M.actor(g).id, 1);
  doAction(g, "bankrupt");
  assert.equal(g.phase, "end");
  assert.equal(g.turn, 0);
  assert.deepEqual(g.players.map(({ cash }) => cash), [1715, 0, 1490]);
});

test("a stalled group can progress through a bot trade and play to a winner", () => {
  const g = fresh("end", 5);
  own(g, 0, [1]);
  own(g, 1, [3]);
  const offer = globalThis.MonopolyBot.choose(g);
  assert.equal(offer.type, "offer");
  assert.deepEqual(offer.deal.right.titles, [3]);
  assert.equal(M.dispatch(g, offer), true);
  assert.equal(globalThis.MonopolyBot.choose(g).type, "accept");
  doAction(g, "accept");
  assert.equal(M.ownsGroup(g, "brown", 0), true);

  g.decks = Object.fromEntries(Object.entries(decks).map(([name, pile]) => [name, pile.map(({ id }) => id)]));
  let seed = 8;
  const dice = () => [0, 1].map(() => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return 1 + Math.floor(seed / 2 ** 32 * 6);
  });
  for (let step = 0; step < 3000 && g.phase !== "won"; step++) {
    const decision = globalThis.MonopolyBot.choose(g);
    assert.equal(M.dispatch(g, decision, dice), true, `turn ${g.turnNo}, ${decision.type}`);
    assert.ok(g.players.every(({ cash }) => cash >= 0));
  }
  assert.equal(g.phase, "won");
});
