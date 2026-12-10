(() => {
  "use strict";

  const { board, groups, cards, tokens, money } = globalThis.MonopolyData;
  const rules = globalThis.Monopoly;
  const q = (selector, root = document) => root.querySelector(selector);
  const esc = (value) => String(value).replace(/[&<>"']/g, (char) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[char]);
  const icon = (id) => `<svg class="icon" aria-hidden="true"><use href="#i-${id}"></use></svg>`;
  const token = (id) => `<svg class="token" aria-hidden="true" style="color:${tokens[id].color}"><use href="#token-${tokens[id].icon}"></use></svg>`;
  const badge = (id) => `<span class="player-badge" style="--tone:${tokens[id].color}">${token(id)}</span>`;
  const band = (tile) => tile.group ? groups[tile.group].color : ({ rail: "#73796e", utility: "#6d9c95" }[tile.kind] || "#b0915b");
  const typeNames = {
    street: "Phố", rail: "Nhà ga", utility: "Tiện ích", chance: "Cơ hội", chest: "Khí vận", go: "Xuất phát",
    jail: "Nhà tù", parking: "Đỗ xe", gojail: "Vào tù", tax: "Thuế",
  };
  const uiButton = (name, label, glyph, style = "secondary", extra = "") =>
    `<button type="button" class="button button-${style}" data-ui="${name}" ${extra}>${glyph ? icon(glyph) : ""}${label}</button>`;
  const button = (action, label, glyph, style = "primary", extra = "") =>
    `<button type="button" class="button button-${style}" data-action="${action}" ${extra}>${glyph ? icon(glyph) : ""}${label}</button>`;

  function coordinates(id) {
    if (id <= 10) return [11 - id, 11];
    if (id <= 20) return [1, 21 - id];
    if (id <= 30) return [id - 19, 1];
    return [11, id - 29];
  }

  const tiles = [];
  const pawns = new Map();
  const corners = { 0: "se", 10: "sw", 20: "nw", 30: "ne" };
  const edges = ["s", "w", "n", "e"];
  const centers = [7, 18, 26, 34, 42, 50, 58, 66, 74, 82, 93];
  const offsets = [[0, 0], [-3.2, -1.3], [3.2, -1.1], [-3.1, 3.1], [3.2, 3], [0, -4.4]];
  const labels = { 0: "Xuất phát", 10: "Nhà tù / Ghé thăm" };

  function prepareBoard() {
    const grid = q("#board");
    grid.setAttribute("role", "group");
    grid.setAttribute("aria-label", "40 ô bàn cờ. Dùng phím mũi tên để duyệt ô.");
    for (const tile of board) {
      const id = tile.id;
      const [column, row] = coordinates(id);
      const cell = document.createElement("button");
      cell.type = "button";
      cell.dataset.ui = "tile";
      cell.dataset.tile = id;
      cell.dataset.kind = tile.kind;
      cell.className = `tile ${corners[id] ? `corner ${corners[id]}` : `edge-${edges[Math.floor(id / 10)]}`}`;
      if (tile.kind === "street") cell.classList.add("street");
      if (tile.kind === "rail") cell.classList.add("railroad");
      if (tile.kind === "utility") cell.classList.add("utility-tile");
      cell.style.gridArea = `${row} / ${column}`;
      if (tile.group) cell.style.setProperty("--band", band(tile));
      cell.title = tile.name;
      cell.tabIndex = id === 0 ? 0 : -1;
      const cost = tile.price ?? tile.amount ?? (id === 0 ? 200 : null);
      const name = labels[id] ?? tile.name;
      cell.innerHTML = `<span class="tile-face" aria-hidden="true">
        ${tile.group ? '<span class="tile-band"></span>' : ""}
        ${tile.icon ? `<svg class="tile-icon"><use href="#i-${tile.icon}"></use></svg>` : ""}
        <span class="tile-name" data-long="${tile.kind === "street" && name.split(" ").some((word) => word.length > 10)}">${esc(name)}</span>
        ${cost ? `<span class="tile-price">${id === 0 ? "+" : ""}${money(cost)}</span>` : ""}
        <span class="tile-buildings"></span><span class="tile-owner"></span>
      </span>`;
      grid.append(cell);
      tiles.push(cell);
    }
    grid.addEventListener("keydown", (event) => {
      const id = Number(event.target.dataset.tile);
      if (!Number.isInteger(id)) return;
      const shift = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[event.key];
      const next = event.key === "Home" ? 0 : event.key === "End" ? 39
        : shift ? (id + shift + board.length) % board.length : null;
      if (next === null) return;
      event.preventDefault();
      makeTileTabStop(next);
      tiles[next].focus();
    });
  }

  function makeTileTabStop(id) {
    for (const cell of tiles) cell.tabIndex = Number(cell.dataset.tile) === id ? 0 : -1;
  }

  function buildings(level) {
    return Array.from({ length: level === 5 ? 1 : level },
      () => `<svg aria-hidden="true"><use href="#model-${level === 5 ? "hotel" : "house"}"></use></svg>`).join("");
  }

  function pawnPosition(id, slot) {
    const [column, row] = coordinates(id);
    const [dx, dy] = offsets[slot];
    return `translate3d(${centers[column - 1] + dx}cqw, ${centers[row - 1] + dy}cqw, 0)`;
  }

  function showBoard(game, motion) {
    const current = rules.current(game);
    const onBoard = rules.active(game);
    const ready = game.phase !== "opening";
    for (const tile of board) {
      const cell = tiles[tile.id];
      const title = game.titles[tile.id];
      const owner = title ? game.players[title.owner] : null;
      const occupied = onBoard.filter((player) => player.pos === tile.id);
      const label = [tile.name];
      if (tile.price) label.push(money(tile.price));
      if (owner) label.push(`Chủ: ${owner.name}`);
      if (title?.mortgaged) label.push("Đã thế chấp");
      if (occupied.length) label.push(occupied.map(({ name }) => name).join(", "));
      cell.setAttribute("aria-label", label.join(". "));
      cell.dataset.owned = Boolean(owner);
      cell.dataset.mortgaged = Boolean(title?.mortgaged);
      cell.dataset.current = ready && tile.id === current.pos && !current.out;
      if (owner) cell.style.setProperty("--owner", tokens[owner.token].color);
      const level = title?.costs.length ?? 0;
      if (cell.dataset.level !== String(level)) {
        cell.dataset.level = level;
        q(".tile-buildings", cell).innerHTML = buildings(level);
      }
    }

    for (const [id, element] of pawns) {
      if (!onBoard.some((player) => player.id === id)) {
        element.remove();
        pawns.delete(id);
      }
    }
    for (const player of onBoard) {
      let element = pawns.get(player.id);
      if (!element) {
        element = document.createElement("div");
        element.className = "pawn";
        element.dataset.player = player.id;
        q("#pawns").append(element);
        pawns.set(player.id, element);
      }
      if (element.dataset.token !== String(player.token)) {
        element.dataset.token = player.token;
        element.innerHTML = token(player.token);
      }
      const slot = onBoard.filter((other) => other.id < player.id && other.pos === player.pos).length;
      const position = pawnPosition(player.pos, slot);
      if (element.style.transform !== position) element.style.transform = position;
      element.dataset.active = player.id === current.id;
      element.style.zIndex = 1 + slot + (player.id === current.id ? 10 : 0);
      if (motion?.player === player.id && motion.path.length > 1 && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
        const keyframes = motion.path.map((id, index) => ({
          transform: index === motion.path.length - 1 ? position : pawnPosition(id, 0),
        }));
        if (motion.jump) keyframes.splice(1, 0, { transform: keyframes[0].transform, opacity: .3, offset: .25 });
        element.getAnimations().forEach((animation) => animation.cancel());
        element.animate(keyframes, { duration: 265, easing: "cubic-bezier(.23, 1, .32, 1)" });
      }
    }
    q("#table-hint").textContent = ready && !current.out
      ? `${current.name} · ${board[current.pos].name}` : "Chọn một ô để xem thông tin";
  }

  const dots = [[], [5], [1, 9], [1, 5, 9], [1, 3, 7, 9], [1, 3, 5, 7, 9], [1, 3, 4, 6, 7, 9]];
  const cube = dots.slice(1).map((pips, i) => `<span class="die-face face-${i + 1}">${pips.map((pip) =>
    `<i class="pip" style="grid-area:${Math.ceil(pip / 3)} / ${(pip - 1) % 3 + 1}"></i>`).join("")}</span>`).join("");

  function diceTray(dice) {
    const values = dice ?? [3, 4];
    const total = dice ? dice[0] + dice[1] : "—";
    return `<div class="dice-tray" aria-label="${dice ? `Xúc xắc: ${dice.join(" và ")}` : "Chưa tung xúc xắc"}">
      <div class="dice-pair" aria-hidden="true">${values.map((value) => `<div class="die" data-face="${value}"><div class="die-cube">${cube}</div></div>`).join("")}</div>
      <div class="dice-total" aria-hidden="true"><strong>${total}</strong><span>${dice ? dice[0] === dice[1] ? "Tung đôi" : "Tổng điểm" : "Chưa tung"}</span></div>
    </div>`;
  }

  function purchase(game) {
    const tile = board[game.pending.id];
    return {
      heading: tile.kind === "street" ? "Đất chưa có chủ" : "Tài sản chưa có chủ",
      text: "Mua theo giá niêm yết hoặc đưa ra đấu giá.",
      detail: `<div class="decision" style="--slip:${band(tile)}"><div><b>${esc(tile.name)}</b><small>${typeNames[tile.kind]}</small></div><strong>${money(tile.price)}</strong></div>`,
      actions: button("buy", `Mua với giá ${money(tile.price)}`, "deed", "primary", rules.current(game).cash < tile.price ? "disabled" : "")
        + button("auction", "Mở đấu giá", "gavel", "secondary"),
    };
  }

  function auction(game, player) {
    const offer = game.pending;
    const tile = board[offer.id];
    const label = tile?.name ?? (offer.kind === "hotel" ? "Khách sạn cuối cùng" : "Nhà cuối cùng");
    const candidate = offer.choices?.find(({ player: id }) => id === player.id);
    const min = rules.bidMin(offer);
    return {
      heading: "Đấu giá", text: `<strong>${esc(player.name)}</strong> đang ra giá. Có ${money(player.cash)} tiền mặt.`,
      detail: `<div class="decision" style="--slip:${tile ? band(tile) : "#c9ab73"}">
        <div><b>${esc(label)}</b><small>${offer.leader === null ? "Chưa có giá" : `Dẫn đầu: ${esc(game.players[offer.leader].name)}`}</small></div>
        <strong>${offer.leader === null ? `Từ ${money(min)}` : money(offer.amount)}</strong>
      </div>`,
      actions: `<form class="bid-controls" id="bid-form">
        ${candidate ? `<label>Ô xây dựng<select name="target">${candidate.tiles.map((id) => `<option value="${id}">${esc(board[id].name)}</option>`).join("")}</select></label>` : ""}
        <label for="bid-amount">Giá đặt ($)</label><div class="bid-line"><input id="bid-amount" name="amount" type="number" inputmode="numeric" min="${min}" max="${player.cash}" step="1" value="${min}" required><button class="button button-primary" type="submit">${icon("gavel")}Đặt giá</button></div>
      </form>${button("pass", "Bỏ qua lượt ra giá", "", "secondary")}`,
    };
  }

  function describeDeal(side) {
    return [
      ...(side.cash ? [money(side.cash)] : []),
      ...side.titles.map((id) => board[id].name),
      ...side.cards.map((id) => `Thẻ ra tù (${typeNames[cards[id].deck]})`),
    ].map(esc).join(", ") || "—";
  }

  function decision(game, player) {
    const name = esc(player.name);
    const pending = game.pending;
    switch (game.phase) {
      case "opening": return {
        heading: "Ai sẽ đi trước?", text: "Tung xúc xắc để chọn người đi đầu.",
        detail: diceTray(null), actions: button("start", "Tung xúc xắc", "dice"),
      };
      case "roll": return {
        heading: `Lượt của ${name}`, text: game.streak
          ? "Tung đôi! Bạn được tung thêm một lần."
          : `Bạn đang ở <strong>${esc(board[player.pos].name)}</strong>.`,
        detail: diceTray(game.dice), actions: button("roll", "Tung xúc xắc", "dice"),
      };
      case "jail": return {
        heading: `${name} đang ở tù`, text: `Còn ${3 - player.jail} cơ hội tung đôi để ra tù.`,
        detail: diceTray(game.dice), actions: button("roll", "Tung tìm số đôi", "dice")
          + `<div class="split-buttons">${button("jailPay", `Trả ${money(rules.BAIL)}`, "coin", "secondary")}
             ${button("jailCard", "Dùng thẻ ra tù", "key", "secondary", player.cards.length ? "" : "disabled")}</div>`,
      };
      case "utility": return {
        heading: "Tính tiền thuê", text: `Tung lại hai xúc xắc để tính phí tại <strong>${esc(board[pending.id].name)}</strong>.`,
        detail: diceTray(game.dice), actions: button("utility", "Tung tính tiền thuê", "dice"),
      };
      case "purchase": return purchase(game);
      case "auction": return auction(game, player);
      case "card": {
        const card = cards[pending.id];
        return {
          heading: "Lật thẻ", text: `${name} vừa rút một thẻ.`,
          detail: `<article class="card-slip" data-deck="${card.deck}"><span>${icon(card.deck)}${typeNames[card.deck]}</span>
            <h3>${esc(card.title)}</h3><p>${esc(card.text)}</p></article>`,
          actions: button("card", card.type === "keep" ? "Giữ thẻ" : "Thực hiện", "check"),
        };
      }
      case "debt": {
        const enough = player.cash >= pending.amount;
        const cannotRaise = rules.liquidValue(game, player.id) < pending.amount;
        const creditor = pending.to === null ? "ngân hàng" : game.players[pending.to].name;
        return {
          heading: "Cần thanh toán", text: `<strong>${name}</strong> nợ ${esc(creditor)} ${money(pending.amount)}.`,
          detail: `<div class="decision"><div><b>${esc(pending.reason)}</b><small>${enough ? "Đã đủ tiền để thanh toán" : "Bán công trình, thế chấp hoặc giao dịch"}</small></div><strong>${money(player.cash)}<small>Tiền mặt</small></strong></div>`,
          actions: enough ? button("payDebt", `Thanh toán ${money(pending.amount)}`, "coin")
            : uiButton("manage", "Huy động tiền", "deed", "primary", `data-player="${player.id}"`)
              + (cannotRaise ? uiButton("bankruptcy", "Xem lựa chọn phá sản", "receipt", "danger") : ""),
        };
      }
      case "transfer": return {
        heading: "Tài sản thế chấp", text: `${name} nhận <strong>${esc(board[pending.id].name)}</strong>. Hãy chọn cách xử lý khoản vay.`,
        detail: `<div class="decision"><div><b>${esc(board[pending.id].name)}</b><small>Giá trị thế chấp</small></div><strong>${money(board[pending.id].mortgage)}</strong></div>`,
        actions: button("transferPay", `Chuộc ngay · ${money(rules.redemption(pending.id))}`, "key")
          + button("transferHold", `Giữ thế chấp · ${money(rules.interest(pending.id))} tiền lãi`, "coin", "secondary"),
      };
      case "trade": return {
        heading: "Đề nghị giao dịch", text: `<strong>${name}</strong> có đồng ý lời đề nghị của ${esc(game.players[pending.a].name)} không?`,
        detail: `<div class="trade-grid">
          <div class="trade-side"><small>Nhận từ ${esc(game.players[pending.a].name)}</small><b>${describeDeal(pending.left)}</b></div>
          <div class="trade-side"><small>${name} trao lại</small><b>${describeDeal(pending.right)}</b></div>
        </div>`,
        actions: `<div class="split-buttons">${button("accept", "Chấp nhận", "check")}${button("reject", "Từ chối", "close", "secondary")}</div>`,
      };
      case "end": return {
        heading: "Xong lượt", text: `Lượt của <strong>${name}</strong> đã xong.`,
        detail: diceTray(game.dice), actions: button("end", "Kết thúc lượt", "next"),
      };
      case "won": return {
        heading: `${name} thắng!`, text: "Người chơi cuối cùng còn lại trên bàn cờ.",
        detail: `<div class="decision">${icon("cup")}<b>${name}</b><strong>${money(player.cash)}</strong></div>`,
        actions: uiButton("new", "Chơi ván mới", "plus", "primary"),
      };
      default: return { heading: "Đang xử lý lượt", text: "", detail: "", actions: "" };
    }
  }

  function renderTurn(game) {
    const panel = q("#turn-panel");
    const player = rules.actor(game);
    const view = decision(game, player);
    const ai = player.bot && !["opening", "won"].includes(game.phase);
    const status = game.phase === "opening" ? "Sẵn sàng" : game.phase === "won" ? "Hoàn tất" : ai ? "Máy đang chơi" : esc(player.name);
    const canTrade = game.players.some((p) => !p.bot && rules.canManage(game, p.id)) && rules.active(game).length > 1;
    panel.innerHTML = `
      <div class="turn-head"><span class="turn-kicker">${icon("flag")} ${game.phase === "opening" ? "Bắt đầu ván" : `Lượt ${String(game.turnNo).padStart(2, "0")}`}</span>
        <span class="turn-badge ${ai ? "bot" : ""}">${status}</span>
      </div>
      <h2 class="turn-title" tabindex="-1">${view.heading}</h2>
      <p class="turn-copy">${view.text}</p>
      <div class="turn-interaction">${view.detail}</div>
      ${ai ? `<p class="bot-status">${esc(player.name)} đang chơi…</p>` : `<div class="turn-actions">${view.actions}</div>`}
      <div class="turn-tools">
        ${uiButton("manage", "Tài sản", "deed", "secondary")}
        ${uiButton("trade", "Giao dịch", "swap", "secondary", canTrade ? "" : "disabled")}
      </div>`;
  }

  function renderPlayers(game) {
    const actor = rules.actor(game);
    q("#players-panel").innerHTML = `<div class="panel-head"><h2 id="players-title">${icon("people")}Người chơi</h2>
        <span class="count">${rules.active(game).length}/${game.players.length}</span></div>
      <ul class="players-list">${game.players.map((player) => {
        const titles = rules.titleIds(game, player.id).length;
        const role = player.out ? "Phá sản" : player.jail !== null ? "Trong tù" : player.bot ? "Máy" : "Người chơi";
        return `<li><button class="player-row" data-ui="manage" data-player="${player.id}" data-out="${player.out}"
          aria-current="${game.phase !== "opening" && player.id === actor.id}" aria-label="Tài sản của ${esc(player.name)}, ${money(player.cash)}">
          ${badge(player.token)}<span class="player-text"><b>${esc(player.name)}</b><small>${role}</small></span>
          <span class="player-funds"><strong>${money(player.cash)}</strong><small>${titles} tài sản</small></span>
        </button></li>`;
      }).join("")}</ul>`;
  }

  function historyList(entries, showTurn = true) {
    return `<ol class="ledger-list">${entries.map((entry) => `<li>${icon(entry.icon)}
      <div><b>${esc(entry.text)}</b>${showTurn || entry.detail ? `<small>${showTurn ? `Lượt ${entry.turn}${entry.detail ? " · " : ""}` : ""}${esc(entry.detail)}</small>` : ""}</div></li>`).join("")}</ol>`;
  }

  function render(game, motion = null) {
    showBoard(game, motion);
    renderTurn(game);
    renderPlayers(game);
    q("#ledger-panel").innerHTML = `<div class="panel-head"><h2 id="ledger-title">${icon("log")}Sổ ván cờ</h2>
      ${uiButton("history", "Xem nhật ký", "chevron", "quiet")}</div>${historyList(game.history.slice(0, 2), false)}`;
    q("#game-status").innerHTML = `<i aria-hidden="true"></i> ${game.phase === "won" ? "Ván đã kết thúc" : "Ván tại máy này"}`;
    q("#announcement").textContent = game.history[0]?.text ?? "";
  }

  globalThis.MonopolyView = { q, esc, icon, token, badge, band, typeNames, button, uiButton,
    prepareBoard, makeTileTabStop, render, historyList, describeDeal, coordinates };
})();
