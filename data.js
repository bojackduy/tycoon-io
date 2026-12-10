(() => {
  "use strict";

  const groups = {
    brown:  { name: "Nâu", color: "#925441", cost: 50 },
    sky:    { name: "Xanh trời", color: "#80b9d0", cost: 50 },
    pink:   { name: "Hồng", color: "#c26f9a", cost: 100 },
    orange: { name: "Cam", color: "#df883c", cost: 100 },
    red:    { name: "Đỏ", color: "#bd463e", cost: 150 },
    yellow: { name: "Vàng", color: "#e5bb49", cost: 150 },
    green:  { name: "Xanh lá", color: "#417d61", cost: 200 },
    blue:   { name: "Xanh biển", color: "#375e9d", cost: 200 },
  };

  const street = (name, group, price, ...rents) => ({ kind: "street", name, group, price, rents });
  const rail = (name) => ({ kind: "rail", name, price: 200 });
  const utility = (name, icon) => ({ kind: "utility", name, icon, price: 150 });
  const space = (kind, name, icon, amount) => ({ kind, name, icon, amount });

  const board = [
    space("go", "Xuất phát", "arrow"),
    street("Mediterranean Avenue", "brown", 60, 2, 10, 30, 90, 160, 250),
    space("chest", "Khí vận", "chest"),
    street("Baltic Avenue", "brown", 60, 4, 20, 60, 180, 320, 450),
    space("tax", "Thuế thu nhập", "tax", 200),
    rail("Reading Railroad"),
    street("Oriental Avenue", "sky", 100, 6, 30, 90, 270, 400, 550),
    space("chance", "Cơ hội", "chance"),
    street("Vermont Avenue", "sky", 100, 6, 30, 90, 270, 400, 550),
    street("Connecticut Avenue", "sky", 120, 8, 40, 100, 300, 450, 600),
    space("jail", "Ghé thăm / Nhà tù", "jail"),
    street("St. Charles Place", "pink", 140, 10, 50, 150, 450, 625, 750),
    utility("Electric Company", "bolt"),
    street("States Avenue", "pink", 140, 10, 50, 150, 450, 625, 750),
    street("Virginia Avenue", "pink", 160, 12, 60, 180, 500, 700, 900),
    rail("Pennsylvania Railroad"),
    street("St. James Place", "orange", 180, 14, 70, 200, 550, 750, 950),
    space("chest", "Khí vận", "chest"),
    street("Tennessee Avenue", "orange", 180, 14, 70, 200, 550, 750, 950),
    street("New York Avenue", "orange", 200, 16, 80, 220, 600, 800, 1000),
    space("parking", "Đỗ xe miễn phí", "parking"),
    street("Kentucky Avenue", "red", 220, 18, 90, 250, 700, 875, 1050),
    space("chance", "Cơ hội", "chance"),
    street("Indiana Avenue", "red", 220, 18, 90, 250, 700, 875, 1050),
    street("Illinois Avenue", "red", 240, 20, 100, 300, 750, 925, 1100),
    rail("B. & O. Railroad"),
    street("Atlantic Avenue", "yellow", 260, 22, 110, 330, 800, 975, 1150),
    street("Ventnor Avenue", "yellow", 260, 22, 110, 330, 800, 975, 1150),
    utility("Water Works", "drop"),
    street("Marvin Gardens", "yellow", 280, 24, 120, 360, 850, 1025, 1200),
    space("gojail", "Vào tù", "guard"),
    street("Pacific Avenue", "green", 300, 26, 130, 390, 900, 1100, 1275),
    street("North Carolina Avenue", "green", 300, 26, 130, 390, 900, 1100, 1275),
    space("chest", "Khí vận", "chest"),
    street("Pennsylvania Avenue", "green", 320, 28, 150, 450, 1000, 1200, 1400),
    rail("Short Line Railroad"),
    space("chance", "Cơ hội", "chance"),
    street("Park Place", "blue", 350, 35, 175, 500, 1100, 1300, 1500),
    space("tax", "Thuế xa xỉ", "tax", 100),
    street("Boardwalk", "blue", 400, 50, 200, 600, 1400, 1700, 2000),
  ].map((tile, id) => ({
    ...tile, id, icon: tile.icon ?? (tile.kind === "rail" ? "train" : null),
    ...(tile.price ? { mortgage: tile.price / 2 } : {}),
  }));
  for (const [id, group] of Object.entries(groups)) {
    group.tiles = board.filter((tile) => tile.group === id).map((tile) => tile.id);
  }

  const card = (id, title, text, type, value, extra) => ({ id, title, text, type, value, extra });
  const decks = {
    chance: [
      card("c-go", "Trở về Xuất phát", "Di chuyển đến ô Xuất phát và nhận $200.", "move", 0),
      card("c-boardwalk", "Hẹn ở Boardwalk", "Tiến đến Boardwalk.", "move", 39),
      card("c-illinois", "Đến Illinois Avenue", "Tiến đến Illinois Avenue. Nếu qua Xuất phát, nhận $200.", "move", 24),
      card("c-charles", "Đến St. Charles Place", "Tiến đến St. Charles Place. Nếu qua Xuất phát, nhận $200.", "move", 11),
      card("c-station-a", "Ga gần nhất", "Tiến đến ga gần nhất. Nếu ga có chủ, trả gấp đôi tiền thuê thông thường.", "nearest", "rail"),
      card("c-station-b", "Chuyến tàu kế tiếp", "Tiến đến ga gần nhất. Nếu ga có chủ, trả gấp đôi tiền thuê thông thường.", "nearest", "rail"),
      card("c-utility", "Đến công ty gần nhất", "Tiến đến công ty tiện ích gần nhất. Nếu có chủ, tung hai xúc xắc và trả 10 lần tổng điểm.", "nearest", "utility"),
      card("c-reading", "Vé đến ga Reading", "Tiến đến Reading Railroad. Nếu qua Xuất phát, nhận $200.", "move", 5),
      card("c-dividend", "Cổ tức", "Ngân hàng trả bạn $50 tiền cổ tức.", "money", 50),
      card("c-bail", "Ra tù miễn phí", "Giữ thẻ để ra tù hoặc đổi với người chơi khác.", "keep"),
      card("c-back", "Lùi ba ô", "Lùi ba ô và thực hiện chỉ dẫn ở ô mới.", "back", 3),
      card("c-jail", "Vào tù ngay", "Đi thẳng vào tù. Không đi qua Xuất phát và không nhận $200.", "jail"),
      card("c-repairs", "Tu sửa bất động sản", "Trả $25 cho mỗi nhà và $100 cho mỗi khách sạn bạn sở hữu.", "repairs", 25, 100),
      card("c-speed", "Phạt quá tốc độ", "Nộp phạt $15 cho ngân hàng.", "money", -15),
      card("c-chair", "Chủ tịch hội đồng", "Trả $50 cho mỗi người chơi còn lại.", "each", -50),
      card("c-loan", "Khoản vay đáo hạn", "Khoản đầu tư của bạn đáo hạn. Nhận $150.", "money", 150),
    ],
    chest: [
      card("t-go", "Trở về Xuất phát", "Di chuyển đến ô Xuất phát và nhận $200.", "move", 0),
      card("t-bank", "Ngân hàng tính nhầm", "Ngân hàng sửa sai và trả bạn $200.", "money", 200),
      card("t-doctor", "Phí khám bệnh", "Trả $50 cho ngân hàng.", "money", -50),
      card("t-stock", "Bán cổ phiếu", "Nhận $50 từ giao dịch cổ phiếu.", "money", 50),
      card("t-bail", "Ra tù miễn phí", "Giữ thẻ để ra tù hoặc đổi với người chơi khác.", "keep"),
      card("t-jail", "Vào tù ngay", "Đi thẳng vào tù. Không đi qua Xuất phát và không nhận $200.", "jail"),
      card("t-holiday", "Quỹ kỳ nghỉ", "Quỹ kỳ nghỉ đáo hạn. Nhận $100.", "money", 100),
      card("t-refund", "Hoàn thuế", "Nhận $20 tiền hoàn thuế.", "money", 20),
      card("t-birthday", "Sinh nhật vui vẻ", "Nhận $10 từ mỗi người chơi còn lại.", "each", 10),
      card("t-life", "Bảo hiểm nhân thọ", "Nhận $100 tiền bảo hiểm.", "money", 100),
      card("t-hospital", "Viện phí", "Trả $100 cho ngân hàng.", "money", -100),
      card("t-school", "Học phí", "Trả $50 cho ngân hàng.", "money", -50),
      card("t-fee", "Phí tư vấn", "Nhận $25 tiền tư vấn.", "money", 25),
      card("t-repairs", "Sửa đường phố", "Trả $40 cho mỗi nhà và $115 cho mỗi khách sạn bạn sở hữu.", "repairs", 40, 115),
      card("t-beauty", "Giải nhì cuộc thi", "Nhận $10 tiền thưởng.", "money", 10),
      card("t-inherit", "Tiền thừa kế", "Nhận $100 tiền thừa kế.", "money", 100),
    ],
  };
  const cards = Object.fromEntries(Object.entries(decks).flatMap(([deck, entries]) =>
    entries.map((entry) => [entry.id, { ...entry, deck }]),
  ));

  const tokens = [
    { name: "Mũ chóp", icon: "hat", color: "#efbe69" },
    { name: "Ô tô", icon: "car", color: "#7bd8ba" },
    { name: "Tàu thủy", icon: "ship", color: "#e88773" },
    { name: "Bốt", icon: "boot", color: "#91b3e7" },
    { name: "Chó nhỏ", icon: "dog", color: "#d6a2e0" },
    { name: "Đê khâu", icon: "thimble", color: "#c5d584" },
  ];
  const names = ["Bạn", "Vivian", "Victor", "Eleanor", "Hugo", "Clara"];
  const defaultPlayers = names.slice(0, 3).map((name, id) => ({ name, bot: id !== 0, token: id }));
  const money = (amount) => `$${amount.toLocaleString("vi-VN")}`;

  globalThis.MonopolyData = { board, groups, decks, cards, tokens, names, defaultPlayers, money };
})();
