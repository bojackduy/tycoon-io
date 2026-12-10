(() => {
  "use strict";

  const { board, groups, decks, cards, tokens, defaultPlayers, money } = globalThis.MonopolyData;
  const AUCTION_START = 10;
  const BAIL = 50;
  const managingPhases = ["roll", "jail", "purchase", "end"];
  const sum = (values) => values.reduce((total, value) => total + value, 0);
  const isAmount = (value) => Number.isSafeInteger(value) && value >= 0;
  const rollDice = () => [1 + Math.floor(Math.random() * 6), 1 + Math.floor(Math.random() * 6)];
  const active = (g) => g.players.filter((player) => !player.out);
  const current = (g) => g.players[g.turn];
  const titleIds = (g, player) => board.filter(({ id }) => g.titles[id]?.owner === player).map(({ id }) => id);
  const around = (g, start) => g.players.map((_, offset) => (start + offset) % g.players.length);
  const interest = (id) => Math.ceil(board[id].mortgage / 10);
  const redemption = (id) => board[id].mortgage + interest(id);
  const levels = (g, id) => g.titles[id].costs.length;

  function shuffled(values) {
    const order = [...values];
    for (let i = order.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [order[i], order[j]] = [order[j], order[i]];
    }
    return order;
  }

  function emptyTitle() {
    return { owner: null, mortgaged: false, costs: [] };
  }

  function createGame(settings = defaultPlayers) {
    const usedTokens = new Set();
    const players = settings.map((entry, id) => {
      let token = entry.token;
      if (!tokens[token] || usedTokens.has(token)) token = tokens.findIndex((_, i) => !usedTokens.has(i));
      usedTokens.add(token);
      return {
        id, name: String(entry.name || `Người chơi ${id + 1}`).trim().slice(0, 20) || `Người chơi ${id + 1}`,
        bot: Boolean(entry.bot), token, pos: 0, cash: 1500, jail: null, cards: [], out: false,
      };
    });
    const g = {
      version: 1, players, titles: board.map((tile) => tile.price ? emptyTitle() : null),
      decks: Object.fromEntries(Object.entries(decks).map(([name, pile]) => [name, shuffled(pile.map(({ id }) => id))])),
      turn: 0, turnNo: 1, phase: "opening", pending: null, dice: null, streak: 0, extra: false,
      queue: [], history: [], eventNo: 0, motion: null,
    };
    record(g, "flag", "Ván mới đã sẵn sàng.", `Mỗi người bắt đầu với ${money(1500)}.`);
    return g;
  }

  function record(g, icon, text, detail = "") {
    g.history.unshift({ id: ++g.eventNo, turn: g.turnNo, icon, text, detail });
    if (g.history.length > 100) g.history.pop();
  }

  function inventory(g) {
    const supply = { house: 32, hotel: 12 };
    for (const title of g.titles) {
      if (!title) continue;
      if (title.costs.length === 5) supply.hotel -= 1;
      else supply.house -= title.costs.length;
    }
    return supply;
  }

  function ownsGroup(g, group, player) {
    return player !== null && groups[group].tiles.every((id) => g.titles[id].owner === player);
  }

  function improvedGroup(g, id) {
    return board[id].group && groups[board[id].group].tiles.some((tile) => levels(g, tile) > 0);
  }

  function rent(g, id, diceTotal = 7, special) {
    const tile = board[id];
    const title = g.titles[id];
    if (!title || title.owner === null || title.mortgaged) return 0;
    if (tile.kind === "street") {
      const level = title.costs.length;
      return tile.rents[level] * (level === 0 && ownsGroup(g, tile.group, title.owner) ? 2 : 1);
    }
    const count = board.filter((other) => other.kind === tile.kind && g.titles[other.id].owner === title.owner).length;
    if (tile.kind === "rail") return [0, 25, 50, 100, 200][count] * (special === "rail" ? 2 : 1);
    return diceTotal * (count === 2 || special === "utility" ? 10 : 4);
  }

  function canManage(g, player) {
    return Boolean(g.players[player] && !g.players[player].out && (
      managingPhases.includes(g.phase) || (g.phase === "debt" && g.pending.from === player)
    ));
  }

  function buildKind(g, id, player) {
    const tile = board[id];
    if (!tile?.group || !ownsGroup(g, tile.group, player)) return null;
    const set = groups[tile.group].tiles;
    const level = levels(g, id);
    if (level >= 5 || set.some((other) => g.titles[other].mortgaged || levels(g, other) < level)) return null;
    return level === 4 ? "hotel" : "house";
  }

  const half = (cost) => Math.floor(cost / 2);
  const proceeds = (title) => sum(title.costs.map(half));

  function assetActions(g, id, player) {
    const title = g.titles[id];
    if (!title || title.owner !== player || !canManage(g, player)) return {};
    const tile = board[id];
    const level = levels(g, id);
    const supply = inventory(g);
    const build = g.phase === "debt" ? null : buildKind(g, id, player);
    const cash = g.players[player].cash;
    return {
      build: build && supply[build] > 0 && cash >= groups[tile.group].cost ? build : null,
      sell: level > 0 && (level < 5 || supply.house >= 4)
        && groups[tile.group].tiles.every((other) => levels(g, other) <= level),
      clear: level === 5 && supply.house < 4,
      mortgage: !title.mortgaged && !improvedGroup(g, id),
      redeem: title.mortgaged && g.phase !== "debt" && cash >= redemption(id),
    };
  }

  function liquidValue(g, player) {
    return g.players[player].cash + sum(titleIds(g, player).map((id) =>
      proceeds(g.titles[id]) + (g.titles[id].mortgaged ? 0 : board[id].mortgage),
    ));
  }

  function transaction(g, from, to, amount, reason) {
    if (amount === 0) return;
    if (from !== null) g.players[from].cash -= amount;
    if (to !== null) g.players[to].cash += amount;
    const text = from === null
      ? `${g.players[to].name} nhận ${money(amount)}.`
      : to === null ? `${g.players[from].name} trả ${money(amount)} cho ngân hàng.`
        : `${g.players[from].name} trả ${g.players[to].name} ${money(amount)}.`;
    record(g, "coin", text, reason);
  }

  function charge(g, payment) {
    const { from, to, amount, reason } = payment;
    if (g.players[from].out || (to !== null && g.players[to].out)) return;
    if (g.players[from].cash >= amount) transaction(g, from, to, amount, reason);
    else {
      g.pending = { from, to, amount, reason };
      g.phase = "debt";
      record(g, "receipt", `${g.players[from].name} cần huy động ${money(amount - g.players[from].cash)}.`, reason);
    }
  }

  function changePhase(g, phase, pending = null) {
    g.phase = phase;
    g.pending = pending;
  }

  function jail(g, player) {
    const from = player.pos;
    player.pos = 10;
    player.jail = 0;
    g.motion = { player: player.id, path: [from, 10], jump: true };
    g.extra = false;
    g.streak = 0;
    record(g, "jail", `${player.name} phải vào tù.`);
  }

  function move(g, player, distance, special) {
    const from = player.pos;
    const count = board.length;
    const path = Array.from({ length: Math.abs(distance) + 1 },
      (_, step) => (from + Math.sign(distance) * step + count) % count);
    player.pos = path.at(-1);
    g.motion = { player: player.id, path };
    if (from + distance >= count) transaction(g, null, player.id, 200, "Đi qua Xuất phát");
    record(g, "pin", `${player.name} đến ${board[player.pos].name}.`);
    g.queue.unshift({ type: "land", player: player.id, special });
  }

  function nextTurn(g) {
    g.queue = [];
    g.turn = around(g, (g.turn + 1) % g.players.length).find((id) => !g.players[id].out);
    g.turnNo += 1;
    g.dice = null;
    g.streak = 0;
    g.extra = false;
    const player = current(g);
    changePhase(g, player.jail === null ? "roll" : "jail");
    record(g, "flag", `Đến lượt ${player.name}.`);
  }

  function finishTurn(g) {
    if (current(g).out) return nextTurn(g);
    const again = g.extra && current(g).jail === null;
    if (!again) g.streak = 0;
    changePhase(g, again ? "roll" : "end");
  }

  function land(g, player, special) {
    const id = player.pos;
    const tile = board[id];
    const title = g.titles[id];
    if (title) {
      if (title.owner === null) changePhase(g, "purchase", { id });
      else if (title.owner !== player.id && !title.mortgaged) {
        if (tile.kind === "utility") changePhase(g, "utility", { id, special });
        else charge(g, { from: player.id, to: title.owner, amount: rent(g, id, 0, special), reason: `Tiền thuê · ${tile.name}` });
      }
      return;
    }
    if (tile.kind === "gojail") jail(g, player);
    if (tile.kind === "tax") charge(g, { from: player.id, to: null, amount: tile.amount, reason: tile.name });
    if (tile.kind === "chest" || tile.kind === "chance") {
      const id = g.decks[tile.kind].shift();
      changePhase(g, "card", { id });
      record(g, tile.kind, `${player.name} rút thẻ “${cards[id].title}”.`);
    }
  }

  function applyCard(g) {
    const player = current(g);
    const drawn = cards[g.pending.id];
    changePhase(g, "resolve");
    if (drawn.type === "keep") {
      player.cards.push(drawn.id);
      return;
    }
    g.decks[drawn.deck].push(drawn.id);
    const { value, extra, title } = drawn;
    const payment = (from, to, amount) => ({ type: "charge", from, to, amount, reason: title });
    switch (drawn.type) {
      case "jail": jail(g, player); break;
      case "move": move(g, player, (value - player.pos + board.length) % board.length || board.length); break;
      case "back": move(g, player, -value); break;
      case "nearest": {
        let steps = 1;
        while (board[(player.pos + steps) % board.length].kind !== value) steps++;
        move(g, player, steps, value);
        break;
      }
      case "money":
        if (value > 0) transaction(g, null, player.id, value, title);
        else g.queue.unshift(payment(player.id, null, -value));
        break;
      case "each":
        g.queue.unshift(...around(g, player.id).slice(1).filter((id) => !g.players[id].out).map((id) =>
          value > 0 ? payment(id, player.id, value) : payment(player.id, id, -value)));
        break;
      case "repairs": {
        const amount = sum(titleIds(g, player.id).map((id) => levels(g, id) === 5 ? extra : levels(g, id) * value));
        g.queue.unshift(payment(player.id, null, amount));
        break;
      }
    }
  }

  function openTurn(g, dice) {
    let tied = active(g);
    while (tied.length > 1) {
      const scores = tied.map((player) => ({ player, score: sum(dice()) }));
      const high = Math.max(...scores.map(({ score }) => score));
      record(g, "dice", "Tung chọn lượt đầu.", scores.map(({ player, score }) => `${player.name}: ${score}`).join(" · "));
      tied = scores.filter(({ score }) => score === high).map(({ player }) => player);
    }
    g.turn = tied[0].id;
    changePhase(g, "roll");
    record(g, "flag", `${current(g).name} đi trước.`);
  }

  function playRoll(g, values) {
    const player = current(g);
    const doubles = values[0] === values[1];
    const wasJailed = g.phase === "jail";
    g.dice = values;
    g.extra = !wasJailed && doubles;
    g.streak = g.extra ? g.streak + 1 : 0;
    const total = sum(values);
    record(g, "dice", `${player.name} tung ${values.join(" + ")}.`, doubles ? "Đôi" : `Tổng ${total}`);
    changePhase(g, "resolve");
    g.queue.push({ type: "finish" });
    if (wasJailed) {
      if (!doubles && ++player.jail < 3) {
        record(g, "jail", `${player.name} vẫn ở trong tù.`, `Lần thử ${player.jail}/3`);
        return;
      }
      if (!doubles) g.queue.unshift({ type: "charge", from: player.id, to: null, amount: BAIL, reason: "Tiền ra tù" });
      g.queue.splice(doubles ? 0 : 1, 0, { type: "release", player: player.id, distance: total });
    } else if (g.streak === 3) {
      record(g, "dice", "Ba lần tung đôi liên tiếp.");
      jail(g, player);
    } else {
      move(g, player, total);
    }
  }

  function buyTitle(g, player, id, price, auction = false) {
    g.players[player].cash -= price;
    g.titles[id].owner = player;
    record(g, auction ? "gavel" : "deed", `${g.players[player].name} ${auction ? "thắng đấu giá" : "mua"} ${board[id].name}.`, money(price));
  }

  const bidMin = (offer) => offer.leader === null ? AUCTION_START : offer.amount + 1;

  function bidQueue(g, offer, start) {
    return around(g, start % g.players.length).filter((id) =>
      !g.players[id].out && id !== offer.leader && g.players[id].cash >= bidMin(offer)
      && (!offer.choices || offer.choices.some((choice) => choice.player === id)),
    );
  }

  function settleAuction(g) {
    const offer = g.pending;
    if (offer.leader !== null) {
      if (offer.kind === "title") buyTitle(g, offer.leader, offer.id, offer.amount, true);
      else build(g, offer.leader, offer.target, offer.amount);
    } else if (offer.request) {
      const { player, id } = offer.request;
      build(g, player, id, groups[board[id].group].cost);
    } else {
      record(g, "gavel", `Không có giá cho ${board[offer.id].name}.`, "Bất động sản vẫn thuộc ngân hàng.");
    }
    changePhase(g, "resolve");
  }

  function beginAuction(g, details, start) {
    const offer = { ...details, leader: null, amount: 0 };
    offer.waiting = bidQueue(g, offer, start);
    if (offer.request) offer.waiting = offer.waiting.filter((id) => id !== offer.request.player);
    changePhase(g, "auction", offer);
    if (offer.waiting.length === 0) settleAuction(g);
    else record(g, "gavel", details.kind === "title" ? `Đấu giá ${board[details.id].name}.`
      : `Tranh mua ${details.kind === "hotel" ? "khách sạn" : "nhà"} cuối cùng.`, `Giá mở: ${money(AUCTION_START)}`);
  }

  function bid(g, amount, target) {
    const offer = g.pending;
    const player = offer.waiting[0];
    if (amount !== null) {
      if (!isAmount(amount) || amount < bidMin(offer) || amount > g.players[player].cash) return false;
      if (offer.choices && !offer.choices.find((item) => item.player === player).tiles.includes(target)) return false;
      Object.assign(offer, { leader: player, amount, target });
      offer.waiting = bidQueue(g, offer, player + 1);
    } else {
      offer.waiting.shift();
    }
    if (offer.waiting.length === 0) settleAuction(g);
    return true;
  }

  function build(g, player, id, cost) {
    g.players[player].cash -= cost;
    g.titles[id].costs.push(cost);
    record(g, "house", `${g.players[player].name} xây ${levels(g, id) === 5 ? "khách sạn" : "nhà"} tại ${board[id].name}.`, money(cost));
  }

  function suspend(g) {
    g.queue.unshift({ type: "restore", phase: g.phase, pending: g.pending });
  }

  function manage(g, action) {
    const { player, id, type } = action;
    const allowed = assetActions(g, id, player);
    if (!allowed[type]) return false;
    const title = g.titles[id];
    const tile = board[id];
    if (type === "build") {
      const kind = allowed.build;
      if (inventory(g)[kind] === 1) {
        const choices = active(g).filter((p) => p.cash >= AUCTION_START).map((p) => ({
          player: p.id,
          tiles: titleIds(g, p.id).filter((tile) => buildKind(g, tile, p.id) === kind),
        })).filter(({ tiles }) => tiles.length);
        if (choices.length > 1) {
          suspend(g);
          beginAuction(g, { kind, choices, request: { player, id } }, player + 1);
          return true;
        }
      }
      build(g, player, id, groups[tile.group].cost);
    } else if (type === "sell") {
      transaction(g, null, player, half(title.costs.pop()), `Bán công trình · ${tile.name}`);
    } else if (type === "clear") {
      const set = groups[tile.group].tiles;
      const amount = sum(set.map((index) => {
        const result = proceeds(g.titles[index]);
        g.titles[index].costs = [];
        return result;
      }));
      transaction(g, null, player, amount, `Bán toàn bộ công trình · nhóm ${groups[tile.group].name}`);
    } else if (type === "mortgage") {
      title.mortgaged = true;
      transaction(g, null, player, tile.mortgage, `Thế chấp · ${tile.name}`);
    } else if (type === "redeem") {
      title.mortgaged = false;
      transaction(g, player, null, redemption(id), `Chuộc thế chấp · ${tile.name}`);
    }
    return true;
  }

  function tradeable(g, player) {
    return titleIds(g, player).filter((id) => !improvedGroup(g, id));
  }

  function tradeError(g, deal) {
    const { a, b, left, right } = deal;
    if (a === b || !canManage(g, a) || !g.players[b] || g.players[b].out) return "Không thể giao dịch giữa hai người chơi này.";
    const validSide = (id, side) => {
      const validList = (selected, allowed) => Array.isArray(selected)
        && new Set(selected).size === selected.length && selected.every((item) => allowed.includes(item));
      return isAmount(side.cash) && side.cash <= g.players[id].cash
        && validList(side.titles, tradeable(g, id)) && validList(side.cards, g.players[id].cards);
    };
    if (!validSide(a, left) || !validSide(b, right)) return "Kiểm tra lại tiền mặt, giấy chủ quyền và thẻ muốn đổi.";
    if ([left, right].every((side) => side.cash === 0 && side.titles.length === 0 && side.cards.length === 0)) {
      return "Chọn ít nhất một món hoặc nhập số tiền cần trao đổi.";
    }
    const fees = (side) => sum(side.titles.filter((id) => g.titles[id].mortgaged).map(interest));
    if (g.players[a].cash - left.cash + right.cash < fees(right)
      || g.players[b].cash - right.cash + left.cash < fees(left)) return "Bên nhận cần đủ tiền trả lãi thế chấp.";
    return "";
  }

  function resolveTrade(g, accept) {
    const { a, b, left, right } = g.pending;
    changePhase(g, "resolve");
    if (!accept) {
      record(g, "swap", `${g.players[b].name} từ chối giao dịch.`);
      return;
    }
    transaction(g, a, b, left.cash, "Giao dịch");
    transaction(g, b, a, right.cash, "Giao dịch");
    const signed = [];
    for (const [from, to, side] of [[a, b, left], [b, a, right]]) {
      g.players[from].cards = g.players[from].cards.filter((id) => !side.cards.includes(id));
      g.players[to].cards.push(...side.cards);
      for (const id of side.titles) {
        g.titles[id].owner = to;
        if (g.titles[id].mortgaged) signed.push({ type: "transfer", player: to, id });
      }
    }
    g.queue.unshift(...signed);
    record(g, "swap", `${g.players[a].name} và ${g.players[b].name} đã giao dịch.`,
      [...left.titles, ...right.titles].map((id) => board[id].name).join(" · "));
  }

  function bankrupt(g) {
    const { from, to } = g.pending;
    const debtor = g.players[from];
    const assets = titleIds(g, from);
    const follow = [];
    let cash = debtor.cash;
    for (const id of assets) {
      const title = g.titles[id];
      cash += proceeds(title);
      if (to === null) {
        g.titles[id] = emptyTitle();
        follow.push({ type: "auction", id, start: (from + 1) % g.players.length });
      } else {
        title.costs = [];
        title.owner = to;
        if (title.mortgaged) follow.push({ type: "transfer", player: to, id });
      }
    }
    if (to === null) for (const id of debtor.cards) g.decks[cards[id].deck].push(id);
    else {
      g.players[to].cash += cash;
      g.players[to].cards.push(...debtor.cards);
    }
    Object.assign(debtor, { cash: 0, cards: [], out: true, jail: null });
    record(g, "receipt", `${debtor.name} phá sản.`, to === null ? "Tài sản trả về ngân hàng."
      : `Tài sản và ${money(cash)} được chuyển cho ${g.players[to].name}.`);
    const remaining = active(g);
    if (remaining.length === 1) {
      changePhase(g, "won", { player: remaining[0].id });
      g.queue = [];
      record(g, "cup", `${remaining[0].name} thắng ván Monopoly!`);
    } else {
      g.queue.unshift(...follow);
      changePhase(g, "resolve");
    }
  }

  function advance(g) {
    while (g.phase === "resolve" && g.queue.length) {
      const task = g.queue.shift();
      const player = g.players[task.player];
      switch (task.type) {
        case "charge": charge(g, task); break;
        case "land": if (!player.out) land(g, player, task.special); break;
        case "finish": finishTurn(g); break;
        case "release":
          if (!player.out) {
            player.jail = null;
            record(g, "jail", `${player.name} ra tù.`);
            if (task.distance) move(g, player, task.distance);
          }
          break;
        case "roll":
          if (current(g).out) nextTurn(g);
          else changePhase(g, "roll");
          break;
        case "auction":
          if (g.titles[task.id].owner === null) beginAuction(g, { kind: "title", id: task.id }, task.start);
          break;
        case "transfer":
          if (g.titles[task.id].owner === task.player && g.titles[task.id].mortgaged) changePhase(g, "transfer", task);
          break;
        case "redeem":
          if (g.titles[task.id].owner === task.player) g.titles[task.id].mortgaged = false;
          break;
        case "restore":
          if (task.phase === "debt") {
            if (!g.players[task.pending.from].out && (task.pending.to === null || !g.players[task.pending.to].out)) {
              changePhase(g, task.phase, task.pending);
            }
          } else if (current(g).out) {
            finishTurn(g);
          } else {
            changePhase(g, task.phase, task.pending);
          }
          break;
      }
    }
  }

  function actor(g) {
    if (g.phase === "auction") return g.players[g.pending.waiting[0]];
    if (g.phase === "debt") return g.players[g.pending.from];
    if (g.phase === "transfer" || g.phase === "won") return g.players[g.pending.player];
    if (g.phase === "trade") return g.players[g.pending.b];
    return current(g);
  }

  function dispatch(g, action, dice = rollDice) {
    const { type } = action;
    const player = current(g);
    const pending = g.pending;
    g.motion = null;
    switch (type) {
      case "start":
        if (g.phase !== "opening") return false;
        openTurn(g, dice);
        break;
      case "roll":
        if (g.phase !== "roll" && g.phase !== "jail") return false;
        playRoll(g, dice());
        break;
      case "utility":
        if (g.phase !== "utility") return false;
        g.dice = dice();
        record(g, "dice", `Tung tiền thuê: ${g.dice.join(" + ")}.`, board[pending.id].name);
        changePhase(g, "resolve");
        charge(g, {
          from: player.id, to: g.titles[pending.id].owner, amount: rent(g, pending.id, sum(g.dice), pending.special),
          reason: `Tiền thuê · ${board[pending.id].name}`,
        });
        break;
      case "buy":
        if (g.phase !== "purchase" || player.cash < board[pending.id].price) return false;
        buyTitle(g, player.id, pending.id, board[pending.id].price);
        changePhase(g, "resolve");
        break;
      case "auction":
        if (g.phase !== "purchase") return false;
        beginAuction(g, { kind: "title", id: pending.id }, player.id);
        break;
      case "bid":
      case "pass":
        if (g.phase !== "auction" || !bid(g, type === "pass" ? null : action.amount, action.target)) return false;
        break;
      case "card":
        if (g.phase !== "card") return false;
        applyCard(g);
        break;
      case "jailPay":
      case "jailCard":
        if (g.phase !== "jail") return false;
        if (type === "jailCard" && !player.cards.length) return false;
        changePhase(g, "resolve");
        g.queue.push({ type: "release", player: player.id }, { type: "roll" });
        if (type === "jailCard") {
          const id = player.cards.shift();
          g.decks[cards[id].deck].push(id);
        } else {
          charge(g, { from: player.id, to: null, amount: BAIL, reason: "Tiền ra tù" });
        }
        break;
      case "payDebt":
        if (g.phase !== "debt" || g.players[pending.from].cash < pending.amount) return false;
        transaction(g, pending.from, pending.to, pending.amount, pending.reason);
        changePhase(g, "resolve");
        break;
      case "bankrupt":
        if (g.phase !== "debt" || liquidValue(g, pending.from) >= pending.amount) return false;
        bankrupt(g);
        break;
      case "end":
        if (g.phase !== "end") return false;
        nextTurn(g);
        break;
      case "build":
      case "sell":
      case "clear":
      case "mortgage":
      case "redeem":
        if (!manage(g, action)) return false;
        break;
      case "offer":
        if (tradeError(g, action.deal)) return false;
        suspend(g);
        changePhase(g, "trade", action.deal);
        record(g, "swap", `${g.players[action.deal.a].name} đề nghị giao dịch với ${g.players[action.deal.b].name}.`);
        break;
      case "accept":
      case "reject":
        if (g.phase !== "trade") return false;
        resolveTrade(g, type === "accept");
        break;
      case "transferHold":
      case "transferPay": {
        if (g.phase !== "transfer") return false;
        const redeem = type === "transferPay";
        if (redeem) g.queue.unshift({ type: "redeem", id: pending.id, player: pending.player });
        changePhase(g, "resolve");
        charge(g, {
          from: pending.player, to: null, amount: redeem ? redemption(pending.id) : interest(pending.id),
          reason: `${redeem ? "Chuộc thế chấp" : "Lãi chuyển nhượng"} · ${board[pending.id].name}`,
        });
        break;
      }
      default: return false;
    }
    advance(g);
    return true;
  }

  globalThis.Monopoly = {
    createGame, dispatch, active, current, actor, rent, inventory, titleIds, ownsGroup, assetActions,
    canManage, tradeable, tradeError, bidMin, levels, liquidValue, interest, redemption, BAIL,
  };
})();
