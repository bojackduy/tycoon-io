(() => {
  "use strict";

  const { board, groups, cards, tokens, money } = globalThis.MonopolyData;
  const game = globalThis.Monopoly;
  const { esc, icon, badge, band, typeNames, button, uiButton, historyList } = globalThis.MonopolyView;

  const option = (value, label, selected) => `<option value="${value}"${selected ? " selected" : ""}>${esc(label)}</option>`;
  const field = (label, element) => `<label class="field">${label}${element}</label>`;
  const playerOptions = (players, id) => players.map((player) => option(player.id, player.name, player.id === id)).join("");
  const footer = (...actions) => `<div class="dialog-foot">${actions.join("")}</div>`;
  const close = () => uiButton("close", "Đóng", "", "secondary");
  const cancel = () => uiButton("close", "Hủy", "", "secondary");

  function frame(title, body, back) {
    return `<div class="dialog-head"><h2 id="dialog-title" tabindex="-1">${title}</h2>
      ${uiButton("close", "", "close", "quiet", 'aria-label="Đóng hộp thoại"')}</div>
      <div class="dialog-body">${back ? `<div class="dialog-back">${uiButton("back", "Quay lại", "", "quiet")}</div>` : ""}${body}</div>`;
  }

  function rules() {
    return {
      title: "Luật chơi",
      body: `<p class="dialog-copy">Mỗi người bắt đầu với ${money(1500)}. Chơi từ 2 đến 6 người; người còn lại cuối cùng sau khi những người khác phá sản sẽ thắng.</p>
        <dl class="rule-list">
          <div><dt>Lượt chơi và Xuất phát</dt><dd>Mỗi người tung hai xúc xắc để chọn người đi trước. Trong lượt, cộng hai mặt để di chuyển. Tung đôi được đi thêm; lần tung đôi thứ ba liên tiếp vào tù ngay, không di chuyển theo lần tung đó. Đến hoặc qua Xuất phát nhận ${money(200)}. Đỗ xe miễn phí không thưởng tiền.</dd></div>
          <div><dt>Mua đất, thu tiền thuê</dt><dd>Ở ô chưa có chủ, mua ngay hoặc mở đấu giá bắt buộc. Mọi người còn chơi đều có thể đặt giá; bắt đầu từ ${money(10)}, tăng ít nhất ${money(1)}. Giá cao nhất thắng khi không còn ai trả cao hơn. Nếu không ai trả giá, ô vẫn thuộc ngân hàng. Khi có người đến tài sản của bạn, hệ thống tự thu tiền thuê nếu ô không thế chấp. Với tiện ích, tung lại xúc xắc để tính tiền.</dd></div>
          <div><dt>Xây nhà và khách sạn</dt><dd>Sở hữu cả nhóm màu và chuộc hết thế chấp trong nhóm trước khi xây. Xây và bán đều giữa các phố. Khi mọi phố có bốn nhà, có thể đổi bốn nhà lấy một khách sạn bằng cách trả thêm phí xây. Ngân hàng có 32 nhà và 12 khách sạn; nếu có tranh mua món cuối, dùng đấu giá.</dd></div>
          <div><dt>Vào tù</dt><dd>Ở đầu lượt, trả ${money(50)}, dùng thẻ ra tù hoặc thử tung đôi. Tung đôi để thoát tù thì đi theo điểm vừa tung và không được tung thêm. Sau lần thử thứ ba thất bại, trả ${money(50)} rồi đi theo điểm đó. Khi ở tù vẫn có thể thu tiền thuê và giao dịch.</dd></div>
          <div><dt>Thế chấp và giao dịch</dt><dd>Bán toàn bộ công trình trong nhóm trước khi thế chấp hoặc trao đổi một phố. Chuộc tài sản với giá thế chấp cộng 10%. Nhận tài sản đang thế chấp thì chuộc ngay hoặc trả 10% để giữ khoản thế chấp. Hai bên có thể đổi tiền mặt, giấy chủ quyền và thẻ ra tù.</dd></div>
          <div><dt>Thiếu tiền và phá sản</dt><dd>Bán công trình, thế chấp hoặc giao dịch để trả nợ. Nếu vẫn không đủ, tài sản và thẻ được chuyển cho chủ nợ. Khi nợ ngân hàng, trả lại tài sản để ngân hàng đấu giá; thẻ ra tù về đáy bộ bài.</dd></div>
        </dl>
        <p class="dialog-copy">Tham khảo <a href="https://instructions.hasbro.com/api/download/C1009_en-sg_monopoly-game.pdf" target="_blank" rel="noreferrer">luật Monopoly Classic của Hasbro</a>.</p>
        ${footer(close())}`,
    };
  }

  function setup(state, g) {
    const busy = !["opening", "won"].includes(g.phase);
    return {
      title: "Ván mới",
      wide: true,
      body: `<p class="dialog-copy">Chọn người, máy và quân cờ. Nếu chơi cùng bạn bè, hãy chuyền thiết bị khi đến lượt.
        ${busy ? "<br><strong>Ván đang chơi sẽ được thay thế khi bạn bấm bắt đầu.</strong>" : ""}</p>
        <form id="setup-form">
          <div class="setup-top">${field("Số người chơi", `<select name="count" data-select="count">
            ${[2, 3, 4, 5, 6].map((number) => option(number, `${number} người`, state.count === number)).join("")}</select>`)}</div>
          ${state.settings.slice(0, state.count).map((player, id) => `<div class="setup-row">
            ${badge(player.token)}
            ${field(`Tên người ${id + 1}`, `<input name="name-${id}" value="${esc(player.name)}" maxlength="20" autocomplete="off">`)}
            ${field(`Vai trò ${id + 1}`, `<select name="bot-${id}">${option(0, "Người", !player.bot)}${option(1, "Máy", player.bot)}</select>`)}
            ${field(`Quân ${id + 1}`, `<select name="token-${id}" data-select="token" data-player="${id}">
              ${tokens.map(({ name }, token) => option(token, name, token === player.token)).join("")}</select>`)}
          </div>`).join("")}
          <p class="field-error" role="alert" id="form-error"></p>
          ${footer(cancel(), `<button class="button button-primary" type="submit">${icon("flag")}Bắt đầu ván</button>`)}
        </form>`,
    };
  }

  function directory(state, g) {
    const kinds = ["street", "rail", "utility"];
    const options = [["all", "Mọi ô"], ["street", "Phố"], ["rail", "Nhà ga"], ["utility", "Tiện ích"], ["special", "Ô đặc biệt"]];
    const list = board.filter((tile) => state.filter === "all" || state.filter === tile.kind
      || (state.filter === "special" && !kinds.includes(tile.kind)));
    return {
      title: "Danh mục ô",
      wide: true,
      body: `<div class="filter-row">${field("Loại ô", `<select data-select="directory">${options.map(([id, name]) => option(id, name, state.filter === id)).join("")}</select>`)}
        <span class="inventory-count">${list.length} ô</span></div>
        <ul class="directory">${list.map((tile) => {
          const owner = g.players[g.titles[tile.id]?.owner];
          return `<li><button type="button" data-ui="tile" data-tile="${tile.id}" style="--band:${band(tile)}">
            <span class="dir-index">${String(tile.id + 1).padStart(2, "0")}</span>
            <span><b>${esc(tile.name)}</b>${owner ? `<br><small>${esc(owner.name)}</small>` : ""}</span>
            ${icon("chevron")}</button></li>`;
        }).join("")}</ul>`,
    };
  }

  const special = {
    go: "Nhận $200 khi đến hoặc đi qua ô này theo hướng tiến.",
    chance: "Rút thẻ trên cùng của bộ Cơ hội và thực hiện chỉ dẫn. Giữ lại thẻ ra tù; những thẻ còn lại về đáy bộ.",
    chest: "Rút thẻ trên cùng của bộ Khí vận và thực hiện chỉ dẫn. Giữ lại thẻ ra tù; những thẻ còn lại về đáy bộ.",
    tax: "Nộp thuế cho ngân hàng. Khoản thuế không chuyển vào ô Đỗ xe.",
    jail: "Chỉ ghé thăm khi đến bằng lượt tung bình thường. Nếu bị đưa vào tù, trả $50, dùng thẻ ra tù hoặc thử tung đôi ở lượt sau.",
    parking: "Nghỉ chân. Khi đến đây, bạn không trả hay nhận tiền.",
    gojail: "Đi thẳng vào nhà tù và kết thúc lượt. Không nhận tiền Xuất phát khi bị chuyển vào tù.",
  };

  function rateRows(tile) {
    if (tile.kind === "street") {
      return [
        ["Đất trống", money(tile.rents[0])], ["Đủ nhóm màu, đất trống", money(tile.rents[0] * 2)],
        ...tile.rents.slice(1).map((amount, index) => [index === 4 ? "1 khách sạn" : `${index + 1} nhà`, money(amount)]),
        ["Chi phí mỗi nhà hoặc nâng cấp khách sạn", money(groups[tile.group].cost)],
      ];
    }
    if (tile.kind === "rail") return [25, 50, 100, 200].map((amount, index) => [`Có ${index + 1} ga`, money(amount)]);
    return [["Có 1 tiện ích", "4 × tổng xúc xắc"], ["Có 2 tiện ích", "10 × tổng xúc xắc"]];
  }

  function assetButtons(g, id, player) {
    if (!g.players[player] || g.players[player].bot) return "";
    const { build, sell, clear, mortgage, redeem } = game.assetActions(g, id, player);
    const data = `data-tile="${id}" data-player="${player}"`;
    const tile = board[id];
    const cost = g.titles[id].costs.at(-1);
    const actions = [
      build ? button("build", `${build === "house" ? "Xây nhà" : "Xây khách sạn"} · ${money(groups[tile.group].cost)}`, "house", "primary", data) : "",
      sell ? button("sell", `Bán ${game.levels(g, id) === 5 ? "khách sạn" : "nhà"} · ${money(Math.floor(cost / 2))}`, "", "secondary", data) : "",
      clear ? uiButton("clear-buildings", "Bán toàn bộ công trình nhóm", "house", "secondary", data) : "",
      mortgage ? button("mortgage", `Thế chấp · ${money(tile.mortgage)}`, "", "secondary", data) : "",
      redeem ? button("redeem", `Chuộc · ${money(game.redemption(id))}`, "key", "secondary", data) : "",
    ].filter(Boolean);
    return actions.length ? `<div class="asset-buttons">${actions.join("")}</div>` : "";
  }

  function tileDetail(state, g) {
    const tile = board[state.id];
    const title = g.titles[tile.id];
    const owner = title ? g.players[title.owner] : null;
    const visitors = game.active(g).filter((player) => player.pos === tile.id);
    return {
      title: esc(tile.name),
      body: `<div class="deed-card">
        <div class="deed-stamp" style="--band:${band(tile)}">${icon(tile.icon ?? "deed")}
          ${tile.group ? `Nhóm ${groups[tile.group].name}` : typeNames[tile.kind]}</div>
        <div class="deed-body">${title ? `<table class="deed-table" aria-label="Giá thuê"><tbody>
          ${rateRows(tile).map(([label, amount]) => `<tr><th scope="row">${label}</th><td>${amount}</td></tr>`).join("")}
          </tbody></table>` : `<p>${special[tile.kind]}${tile.amount ? ` Số tiền: <strong>${money(tile.amount)}</strong>.` : ""}</p>`}</div>
      </div>
      ${title ? `<div class="deed-summary">
        <span>Giá mua<b>${money(tile.price)}</b></span><span>Giá trị thế chấp<b>${money(tile.mortgage)}</b></span>
        <span>Chủ sở hữu<b>${owner ? esc(owner.name) : "Ngân hàng"}</b></span>
        <span>Trạng thái<b>${title.mortgaged ? "Đã thế chấp" : title.costs.length === 5 ? "1 khách sạn" : title.costs.length ? `${title.costs.length} nhà` : "Chưa xây công trình"}</b></span>
      </div>` : ""}
      ${visitors.length ? `<p class="dialog-status">Đang ở ô này: ${visitors.map(({ name }) => esc(name)).join(", ")}.</p>` : ""}
      ${owner ? assetButtons(g, tile.id, owner.id) : ""}
      ${footer(close())}`,
    };
  }

  function assetStatus(g, id) {
    const title = g.titles[id];
    if (title.mortgaged) return "Đã thế chấp";
    if (title.costs.length === 5) return "1 khách sạn";
    if (title.costs.length) return `${title.costs.length} nhà`;
    const group = board[id].group;
    if (group && game.ownsGroup(g, group, title.owner)) return "Đủ nhóm màu";
    return "Chưa xây";
  }

  function assets(state, g) {
    const player = g.players[state.player];
    const supply = game.inventory(g);
    const ids = game.titleIds(g, player.id);
    return {
      title: "Tài sản",
      wide: true,
      body: `<div class="filter-row">${field("Người chơi", `<select data-select="assets">${playerOptions(g.players, player.id)}</select>`)}
        <span class="inventory-count">Ngân hàng còn <b>${supply.house} nhà</b><br>và <b>${supply.hotel} khách sạn</b></span></div>
        <p class="dialog-copy"><strong>${esc(player.name)}:</strong> ${money(player.cash)} tiền mặt · ${player.cards.length} thẻ ra tù.</p>
        ${ids.length ? `<div class="asset-list">${ids.map((id) => `<div class="asset-entry" style="--band:${band(board[id])}">
          <div class="asset-title"><button type="button" data-ui="tile" data-tile="${id}">${esc(board[id].name)}</button><small>${assetStatus(g, id)}</small></div>
          ${assetButtons(g, id, player.id)}</div>`).join("")}</div>` : `<p class="dialog-copy">Chưa có giấy chủ quyền nào.</p>`}
        ${state.message ? `<p class="dialog-status" role="status">${esc(state.message)}</p>` : ""}
        ${footer(uiButton("trade", "Giao dịch", "swap", "secondary", `data-player="${player.id}" ${!player.bot && game.canManage(g, player.id) ? "" : "disabled"}`), close())}`,
    };
  }

  function tradeSide(g, id, side) {
    const player = g.players[id];
    const properties = game.tradeable(g, id);
    return `<div class="trade-side"><h3>${esc(player.name)} trao</h3>
      ${field("Tiền mặt ($)", `<input type="number" inputmode="numeric" name="${side}-cash" min="0" max="${player.cash}" value="0" step="1" required>`)}
      <small>Có ${money(player.cash)}</small>
      ${properties.map((property) => `<label class="choice"><input type="checkbox" name="${side}-title" value="${property}">
        <span>${esc(board[property].name)}${g.titles[property].mortgaged ? " (thế chấp)" : ""}</span></label>`).join("")}
      ${player.cards.map((id) => `<label class="choice"><input type="checkbox" name="${side}-card" value="${id}">
        Thẻ ra tù (${typeNames[cards[id].deck]})</label>`).join("")}
      ${!properties.length && !player.cards.length ? "<small>Không có tài sản hoặc thẻ để đổi.</small>" : ""}
    </div>`;
  }

  function trade(state, g) {
    const allowed = game.active(g).filter((p) => !p.bot && game.canManage(g, p.id));
    const opponents = game.active(g).filter((p) => p.id !== state.from);
    return {
      title: "Giao dịch",
      wide: true,
      body: `<p class="dialog-copy">Chọn hai bên. Bạn có thể đổi tiền, giấy chủ quyền không có công trình trong nhóm, và thẻ ra tù.</p>
        <div class="trade-grid filter-row">
          ${field("Người đề nghị", `<select data-select="trade-from">${playerOptions(allowed, state.from)}</select>`)}
          ${field("Giao dịch với", `<select data-select="trade-to">${playerOptions(opponents, state.to)}</select>`)}
        </div>
        <form id="trade-form"><div class="trade-grid">${tradeSide(g, state.from, "left")}${tradeSide(g, state.to, "right")}</div>
          <p id="form-error" class="field-error" role="alert"></p>
          ${footer(cancel(), `<button class="button button-primary" type="submit">${icon("swap")}Gửi đề nghị</button>`)}
        </form>`,
    };
  }

  function bankruptcy(_state, g) {
    const player = g.players[g.pending.from];
    return {
      title: "Xác nhận phá sản",
      body: `<p class="dialog-copy">${esc(player.name)} phải trả ${money(g.pending.amount)}, nhưng chỉ có thể huy động tối đa
        ${money(game.liquidValue(g, player.id))} từ tiền mặt, bán công trình và thế chấp.
        Sau khi xác nhận, ${esc(player.name)} sẽ rời ván và giao tài sản cho chủ nợ.</p>
        ${footer(cancel(), button("bankrupt", "Tuyên bố phá sản", "receipt", "danger"))}`,
    };
  }

  function clearBuildings(state) {
    const tile = board[state.id];
    return {
      title: "Bán toàn bộ công trình?",
      body: `<p class="dialog-copy">Ngân hàng không có bốn nhà để đổi lấy khách sạn. Bạn có thể bán toàn bộ nhà và khách sạn
        trong nhóm ${groups[tile.group].name} cho ngân hàng với giá bằng nửa giá mua.</p>
        ${footer(uiButton("back", "Hủy", "", "secondary"), button("clear", "Bán công trình", "house", "danger", `data-player="${state.player}" data-tile="${state.id}"`))}`,
    };
  }

  function history(_state, g) {
    return {
      title: "Sổ ván cờ",
      body: `<div class="history-dialog">${historyList(g.history)}</div>${footer(close())}`,
    };
  }

  const windows = { rules, new: setup, directory, tile: tileDetail, manage: assets, trade, bankruptcy, "clear-buildings": clearBuildings, history };

  function render(container, state, g, back) {
    const view = windows[state.type](state, g);
    container.dataset.wide = Boolean(view.wide);
    container.innerHTML = frame(view.title, view.body, back);
  }

  globalThis.MonopolyDialogs = { render };
})();
