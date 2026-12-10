(() => {
  "use strict";

  const { board, groups } = globalThis.MonopolyData;
  const { actor, active, assetActions, bidMin, interest, liquidValue, redemption, titleIds, tradeable, tradeError } = globalThis.Monopoly;
  const sum = (values) => values.reduce((total, value) => total + value, 0);

  function neighborhood(g, id, player) {
    const tile = board[id];
    const family = tile.group ? groups[tile.group].tiles : board.filter((other) => other.kind === tile.kind).map(({ id }) => id);
    return family.filter((other) => other !== id && g.titles[other].owner === player).length;
  }

  function worth(g, id, player) {
    const tile = board[id];
    const owned = neighborhood(g, id, player);
    return Math.round(tile.price * (0.88 + owned * (tile.group ? 0.44 : 0.14)))
      - (g.titles[id].mortgaged ? redemption(id) : 0);
  }

  function likesDeal(g, { a, b, left, right }) {
    const value = (side) => side.cash + side.cards.length * 45
      + side.titles.reduce((sum, id) => sum + worth(g, id, b), 0);
    const cash = g.players[b].cash + left.cash - right.cash
      - left.titles.filter((id) => g.titles[id].mortgaged).reduce((sum, id) => sum + interest(id), 0);
    if (cash < Math.min(120, g.players[b].cash)) return false;
    const blocksSet = left.titles.some((id) => board[id].group
      && right.titles.some((other) => board[other].group === board[id].group));
    if (blocksSet && value(left) < value(right) + 80) return false;
    const completesOpponentSet = right.titles.some((id) => board[id].group
      && groups[board[id].group].tiles.every((other) => g.titles[other].owner === a || right.titles.includes(other)));
    return value(left) >= Math.ceil(value(right) * (completesOpponentSet ? 1.3 : 1.04));
  }

  function relief(g, player) {
    const ids = titleIds(g, player.id);
    for (const type of ["sell", "clear", "mortgage"]) {
      const id = ids.find((id) => assetActions(g, id, player.id)[type]);
      if (id !== undefined) return { type, player: player.id, id };
    }
    return { type: "bankrupt" };
  }

  function negotiate(g, player) {
    const partners = active(g).filter((other) => other.bot && other.id !== player.id);
    let best;
    let bestScore = 0;
    for (const { tiles } of Object.values(groups)) {
      const missing = tiles.filter((id) => g.titles[id].owner !== player.id);
      if (missing.length === 0 || missing.length === tiles.length) continue;
      for (const partner of partners) {
        const offered = tradeable(g, partner.id).filter((id) => missing.includes(id));
        if (!offered.length) continue;
        const completes = offered.length === missing.length;
        const price = Math.max(10, Math.ceil(sum(offered.map((id) => worth(g, id, partner.id))) * (completes ? 1.3 : 1.04)));
        const value = sum(offered.map((id) => worth(g, id, player.id))) * (completes ? 1.55 : 1.12);
        const score = value - price;
        if (score <= bestScore || player.cash - price < 220) continue;
        const deal = {
          a: player.id, b: partner.id,
          left: { cash: price, titles: [], cards: [] },
          right: { cash: 0, titles: offered, cards: [] },
        };
        if (tradeError(g, deal) || !likesDeal(g, deal)) continue;
        best = { type: "offer", deal };
        bestScore = score;
      }
    }
    return best;
  }

  function invest(g, player) {
    const ids = titleIds(g, player.id).reverse();
    const reserve = g.turnNo < 12 ? 300 : 220;
    const build = ids.find((id) => assetActions(g, id, player.id).build
      && player.cash - groups[board[id].group].cost >= reserve);
    if (build !== undefined) return { type: "build", player: player.id, id: build };
    const redeem = ids.find((id) => assetActions(g, id, player.id).redeem && player.cash - redemption(id) >= reserve + 100);
    if (redeem !== undefined) return { type: "redeem", player: player.id, id: redeem };
    return negotiate(g, player) ?? { type: "end" };
  }

  function choose(g) {
    const player = actor(g);
    switch (g.phase) {
      case "roll": return { type: "roll" };
      case "jail":
        if (player.cards.length) return { type: "jailCard" };
        if (g.turnNo < 18 && player.cash > 320) return { type: "jailPay" };
        return { type: "roll" };
      case "utility": return { type: "utility" };
      case "purchase": {
        const tile = board[g.pending.id];
        const reserve = neighborhood(g, tile.id, player.id) > 0 ? 90 : 155;
        return { type: player.cash >= tile.price + reserve ? "buy" : "auction" };
      }
      case "auction": {
        const offer = g.pending;
        const min = bidMin(offer);
        let target = offer.id;
        let limit;
        if (offer.kind === "title") limit = worth(g, target, player.id);
        else {
          target = offer.choices.find(({ player: id }) => player.id === id).tiles.at(-1);
          limit = groups[board[target].group].cost + 15;
        }
        const comfortable = Math.min(limit, player.cash - 100);
        return comfortable >= min
          ? { type: "bid", amount: Math.min(comfortable, min + 5), target }
          : { type: "pass" };
      }
      case "card": return { type: "card" };
      case "debt":
        if (player.cash >= g.pending.amount) return { type: "payDebt" };
        if (liquidValue(g, player.id) < g.pending.amount) return { type: "bankrupt" };
        return relief(g, player);
      case "trade": return { type: likesDeal(g, g.pending) ? "accept" : "reject" };
      case "transfer": return { type: player.cash >= redemption(g.pending.id) + 200 ? "transferPay" : "transferHold" };
      case "end": return invest(g, player);
      default: return null;
    }
  }

  globalThis.MonopolyBot = { choose };
})();
