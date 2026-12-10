use serde::{Deserialize, Serialize};

pub type Money = i64;
pub type Space = usize;
pub type CardId = usize;
pub const BOARD_LEN: usize = 40;
pub const START_CASH: Money = 1_500;
pub const SALARY: Money = 200;
pub const BAIL: Money = 50;
pub const AUCTION_START: Money = 10;

pub fn money(amount: Money) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut display = if amount < 0 { "-$" } else { "$" }.to_owned();
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index).is_multiple_of(3) {
            display.push(if crate::lang::en() { ',' } else { '.' });
        }
        display.push(digit);
    }
    display
}

pub const NAMES: [&str; 6] = ["Bạn", "Vivian", "Victor", "Eleanor", "Hugo", "Clara"];
pub const TOKENS: [([&str; 2], char, u32); 6] = [
    (["Mũ chóp", "Top hat"], 'A', 0xefbe69),
    (["Ô tô", "Race car"], 'B', 0x7bd8ba),
    (["Tàu thủy", "Ship"], 'C', 0xff9c8e),
    (["Bốt", "Boot"], 'D', 0xa7c6f5),
    (["Chó nhỏ", "Dog"], 'E', 0xe3b5ed),
    (["Đê khâu", "Thimble"], 'F', 0xd4e68c),
];

pub fn token_name(token: usize) -> &'static str {
    TOKENS[token].0[crate::lang::idx()]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Brown,
    Sky,
    Pink,
    Orange,
    Red,
    Yellow,
    Green,
    Blue,
}

impl Group {
    pub const ALL: [Self; 8] = [
        Self::Brown,
        Self::Sky,
        Self::Pink,
        Self::Orange,
        Self::Red,
        Self::Yellow,
        Self::Green,
        Self::Blue,
    ];

    pub fn info(self) -> (&'static str, u32, Money) {
        let (name, color, cost) = match self {
            Self::Brown => (["Nâu", "Brown"], 0xd09a81, 50),
            Self::Sky => (["Xanh trời", "Light blue"], 0x91d2ea, 50),
            Self::Pink => (["Hồng", "Pink"], 0xe795be, 100),
            Self::Orange => (["Cam", "Orange"], 0xf4ad67, 100),
            Self::Red => (["Đỏ", "Red"], 0xf27a70, 150),
            Self::Yellow => (["Vàng", "Yellow"], 0xeac964, 150),
            Self::Green => (["Xanh lá", "Green"], 0x82cfa6, 200),
            Self::Blue => (["Xanh biển", "Dark blue"], 0x94acf0, 200),
        };
        (name[crate::lang::idx()], color, cost)
    }

    pub fn spaces(self) -> impl Iterator<Item = Space> {
        BOARD
            .iter()
            .enumerate()
            .filter_map(move |(id, tile)| (tile.group() == Some(self)).then_some(id))
    }

    pub fn cost(self) -> Money {
        self.info().2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deck {
    Chance,
    Chest,
}

impl Deck {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chance => tr!("Cơ hội", "Chance"),
            Self::Chest => tr!("Khí vận", "Community Chest"),
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Chance => 0,
            Self::Chest => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Go,
    Street(Group, [Money; 6]),
    Draw(Deck),
    Tax(Money),
    Rail,
    Utility,
    Jail,
    Parking,
    GoToJail,
}

#[derive(Clone, Copy)]
pub struct Tile {
    names: [&'static str; 2],
    shorts: [&'static str; 2],
    pub kind: Kind,
    pub price: Money,
}

impl Tile {
    pub fn name(self) -> &'static str {
        self.names[crate::lang::idx()]
    }

    pub fn short(self) -> &'static str {
        self.shorts[crate::lang::idx()]
    }

    pub fn group(self) -> Option<Group> {
        match self.kind {
            Kind::Street(group, _) => Some(group),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self.kind {
            Kind::Street(group, _) => group.info().0,
            Kind::Rail => tr!("Nhà ga", "Railroad"),
            Kind::Utility => tr!("Tiện ích", "Utility"),
            Kind::Draw(deck) => deck.label(),
            Kind::Go => tr!("Xuất phát", "GO"),
            Kind::Tax(_) => tr!("Thuế", "Tax"),
            Kind::Jail => tr!("Nhà tù", "Jail"),
            Kind::Parking => tr!("Đỗ xe", "Parking"),
            Kind::GoToJail => tr!("Vào tù", "Go to jail"),
        }
    }

    pub fn mortgage(self) -> Money {
        self.price / 2
    }

    pub fn interest(self) -> Money {
        (self.mortgage() + 9) / 10
    }

    pub fn redemption(self) -> Money {
        self.mortgage() + self.interest()
    }
}

const fn space(names: [&'static str; 2], shorts: [&'static str; 2], kind: Kind) -> Tile {
    Tile {
        names,
        shorts,
        kind,
        price: 0,
    }
}

const fn street(
    name: &'static str,
    short: &'static str,
    group: Group,
    price: Money,
    rents: [Money; 6],
) -> Tile {
    Tile {
        names: [name; 2],
        shorts: [short; 2],
        kind: Kind::Street(group, rents),
        price,
    }
}

const fn station(name: &'static str, short: &'static str) -> Tile {
    Tile {
        names: [name; 2],
        shorts: [short; 2],
        kind: Kind::Rail,
        price: 200,
    }
}

const fn utility(name: &'static str, shorts: [&'static str; 2]) -> Tile {
    Tile {
        names: [name; 2],
        shorts,
        kind: Kind::Utility,
        price: 150,
    }
}

use Group::*;

#[rustfmt::skip]
pub const BOARD: [Tile; BOARD_LEN] = [
    space(["Xuất phát", "GO"], ["Xuất", "GO"], Kind::Go),
    street("Mediterranean Avenue", "Med.", Brown, 60, [2, 10, 30, 90, 160, 250]),
    space(["Khí vận", "Community Chest"], ["Khí vận", "Chest"], Kind::Draw(Deck::Chest)),
    street("Baltic Avenue", "Baltic", Brown, 60, [4, 20, 60, 180, 320, 450]),
    space(["Thuế thu nhập", "Income Tax"], ["Thuế", "Tax"], Kind::Tax(200)),
    station("Reading Railroad", "Reading"),
    street("Oriental Avenue", "Orient.", Sky, 100, [6, 30, 90, 270, 400, 550]),
    space(["Cơ hội", "Chance"], ["Cơ hội", "Chance"], Kind::Draw(Deck::Chance)),
    street("Vermont Avenue", "Vermont", Sky, 100, [6, 30, 90, 270, 400, 550]),
    street("Connecticut Avenue", "Conn.", Sky, 120, [8, 40, 100, 300, 450, 600]),
    space(["Nhà tù / Ghé thăm", "Jail / Just Visiting"], ["Nhà tù", "Jail"], Kind::Jail),
    street("St. Charles Place", "Charles", Pink, 140, [10, 50, 150, 450, 625, 750]),
    utility("Electric Company", ["Điện", "Electric"]),
    street("States Avenue", "States", Pink, 140, [10, 50, 150, 450, 625, 750]),
    street("Virginia Avenue", "Virg.", Pink, 160, [12, 60, 180, 500, 700, 900]),
    station("Pennsylvania Railroad", "Penn RR"),
    street("St. James Place", "James", Orange, 180, [14, 70, 200, 550, 750, 950]),
    space(["Khí vận", "Community Chest"], ["Khí vận", "Chest"], Kind::Draw(Deck::Chest)),
    street("Tennessee Avenue", "Tenn.", Orange, 180, [14, 70, 200, 550, 750, 950]),
    street("New York Avenue", "N. York", Orange, 200, [16, 80, 220, 600, 800, 1000]),
    space(["Đỗ xe miễn phí", "Free Parking"], ["Đỗ xe", "Parking"], Kind::Parking),
    street("Kentucky Avenue", "Kent.", Red, 220, [18, 90, 250, 700, 875, 1050]),
    space(["Cơ hội", "Chance"], ["Cơ hội", "Chance"], Kind::Draw(Deck::Chance)),
    street("Indiana Avenue", "Indiana", Red, 220, [18, 90, 250, 700, 875, 1050]),
    street("Illinois Avenue", "Illinois", Red, 240, [20, 100, 300, 750, 925, 1100]),
    station("B. & O. Railroad", "B. & O."),
    street("Atlantic Avenue", "Atlantic", Yellow, 260, [22, 110, 330, 800, 975, 1150]),
    street("Ventnor Avenue", "Ventnor", Yellow, 260, [22, 110, 330, 800, 975, 1150]),
    utility("Water Works", ["Nước", "Water"]),
    street("Marvin Gardens", "Marvin", Yellow, 280, [24, 120, 360, 850, 1025, 1200]),
    space(["Vào tù", "Go To Jail"], ["Vào tù", "To jail"], Kind::GoToJail),
    street("Pacific Avenue", "Pacific", Green, 300, [26, 130, 390, 900, 1100, 1275]),
    street("North Carolina Avenue", "N. Car.", Green, 300, [26, 130, 390, 900, 1100, 1275]),
    space(["Khí vận", "Community Chest"], ["Khí vận", "Chest"], Kind::Draw(Deck::Chest)),
    street("Pennsylvania Avenue", "Penn.", Green, 320, [28, 150, 450, 1000, 1200, 1400]),
    station("Short Line Railroad", "Short"),
    space(["Cơ hội", "Chance"], ["Cơ hội", "Chance"], Kind::Draw(Deck::Chance)),
    street("Park Place", "Park", Blue, 350, [35, 175, 500, 1100, 1300, 1500]),
    space(["Thuế xa xỉ", "Luxury Tax"], ["Thuế", "Tax"], Kind::Tax(100)),
    street("Boardwalk", "Boardw.", Blue, 400, [50, 200, 600, 1400, 1700, 2000]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardEffect {
    Move(Space),
    Nearest(Kind),
    Money(Money),
    Keep,
    Back(u8),
    Jail,
    Repairs(Money, Money),
    Each(Money),
}

pub struct Card {
    titles: [&'static str; 2],
    texts: [&'static str; 2],
    pub effect: CardEffect,
}

impl Card {
    pub const fn deck(id: CardId) -> Deck {
        if id < 16 { Deck::Chance } else { Deck::Chest }
    }

    pub fn title(&self) -> &'static str {
        self.titles[crate::lang::idx()]
    }

    pub fn text(&self) -> &'static str {
        self.texts[crate::lang::idx()]
    }
}

const fn card(titles: [&'static str; 2], texts: [&'static str; 2], effect: CardEffect) -> Card {
    Card {
        titles,
        texts,
        effect,
    }
}

use CardEffect::*;

#[rustfmt::skip]
pub const CARDS: [Card; 32] = [
    card(["Trở về Xuất phát", "Advance to GO"], ["Di chuyển đến ô Xuất phát và nhận $200.", "Advance to GO and collect $200."], Move(0)),
    card(["Hẹn ở Boardwalk", "Take a walk on the Boardwalk"], ["Tiến đến Boardwalk.", "Advance to Boardwalk."], Move(39)),
    card(["Đến Illinois Avenue", "Advance to Illinois Avenue"], ["Tiến đến Illinois Avenue. Nếu qua Xuất phát, nhận $200.", "Advance to Illinois Avenue. If you pass GO, collect $200."], Move(24)),
    card(["Đến St. Charles Place", "Advance to St. Charles Place"], ["Tiến đến St. Charles Place. Nếu qua Xuất phát, nhận $200.", "Advance to St. Charles Place. If you pass GO, collect $200."], Move(11)),
    card(["Ga gần nhất", "Nearest railroad"], ["Tiến đến ga gần nhất. Nếu ga có chủ, trả gấp đôi tiền thuê thông thường.", "Advance to the nearest railroad. If it is owned, pay twice the normal rent."], Nearest(Kind::Rail)),
    card(["Chuyến tàu kế tiếp", "Next train"], ["Tiến đến ga gần nhất. Nếu ga có chủ, trả gấp đôi tiền thuê thông thường.", "Advance to the nearest railroad. If it is owned, pay twice the normal rent."], Nearest(Kind::Rail)),
    card(["Đến công ty gần nhất", "Nearest utility"], ["Tiến đến công ty tiện ích gần nhất. Nếu có chủ, tung hai xúc xắc và trả 10 lần tổng điểm.", "Advance to the nearest utility. If it is owned, roll the dice and pay ten times the total."], Nearest(Kind::Utility)),
    card(["Vé đến ga Reading", "Ride the Reading"], ["Tiến đến Reading Railroad. Nếu qua Xuất phát, nhận $200.", "Take a trip to Reading Railroad. If you pass GO, collect $200."], Move(5)),
    card(["Cổ tức", "Dividend"], ["Ngân hàng trả bạn $50 tiền cổ tức.", "The bank pays you a $50 dividend."], Money(50)),
    card(["Ra tù miễn phí", "Get Out of Jail Free"], ["Giữ thẻ để ra tù hoặc đổi với người chơi khác.", "Keep this card to leave jail, or trade it."], Keep),
    card(["Lùi ba ô", "Go back three"], ["Lùi ba ô và thực hiện chỉ dẫn ở ô mới.", "Go back three squares and follow that square."], Back(3)),
    card(["Vào tù ngay", "Go to jail"], ["Đi thẳng vào tù. Không đi qua Xuất phát và không nhận $200.", "Go directly to jail. Do not pass GO, do not collect $200."], Jail),
    card(["Tu sửa bất động sản", "General repairs"], ["Trả $25 cho mỗi nhà và $100 cho mỗi khách sạn bạn sở hữu.", "Pay $25 for each house and $100 for each hotel you own."], Repairs(25, 100)),
    card(["Phạt quá tốc độ", "Speeding fine"], ["Nộp phạt $15 cho ngân hàng.", "Pay a $15 fine to the bank."], Money(-15)),
    card(["Chủ tịch hội đồng", "Chairman of the board"], ["Trả $50 cho mỗi người chơi còn lại.", "Pay each other player $50."], Each(-50)),
    card(["Khoản vay đáo hạn", "Building loan matures"], ["Khoản đầu tư của bạn đáo hạn. Nhận $150.", "Your building loan matures. Collect $150."], Money(150)),
    card(["Trở về Xuất phát", "Advance to GO"], ["Di chuyển đến ô Xuất phát và nhận $200.", "Advance to GO and collect $200."], Move(0)),
    card(["Ngân hàng tính nhầm", "Bank error in your favour"], ["Ngân hàng sửa sai và trả bạn $200.", "Bank error in your favour. Collect $200."], Money(200)),
    card(["Phí khám bệnh", "Doctor's fee"], ["Trả $50 cho ngân hàng.", "Pay $50 to the bank."], Money(-50)),
    card(["Bán cổ phiếu", "Sale of stock"], ["Nhận $50 từ giao dịch cổ phiếu.", "From the sale of stock you get $50."], Money(50)),
    card(["Ra tù miễn phí", "Get Out of Jail Free"], ["Giữ thẻ để ra tù hoặc đổi với người chơi khác.", "Keep this card to leave jail, or trade it."], Keep),
    card(["Vào tù ngay", "Go to jail"], ["Đi thẳng vào tù. Không đi qua Xuất phát và không nhận $200.", "Go directly to jail. Do not pass GO, do not collect $200."], Jail),
    card(["Quỹ kỳ nghỉ", "Holiday fund"], ["Quỹ kỳ nghỉ đáo hạn. Nhận $100.", "Your holiday fund matures. Collect $100."], Money(100)),
    card(["Hoàn thuế", "Tax refund"], ["Nhận $20 tiền hoàn thuế.", "Income tax refund. Collect $20."], Money(20)),
    card(["Sinh nhật vui vẻ", "Happy birthday"], ["Nhận $10 từ mỗi người chơi còn lại.", "Collect $10 from every other player."], Each(10)),
    card(["Bảo hiểm nhân thọ", "Life insurance"], ["Nhận $100 tiền bảo hiểm.", "Life insurance matures. Collect $100."], Money(100)),
    card(["Viện phí", "Hospital fees"], ["Trả $100 cho ngân hàng.", "Pay $100 in hospital fees."], Money(-100)),
    card(["Học phí", "School fees"], ["Trả $50 cho ngân hàng.", "Pay $50 in school fees."], Money(-50)),
    card(["Phí tư vấn", "Consultancy fee"], ["Nhận $25 tiền tư vấn.", "Receive a $25 consultancy fee."], Money(25)),
    card(["Sửa đường phố", "Street repairs"], ["Trả $40 cho mỗi nhà và $115 cho mỗi khách sạn bạn sở hữu.", "Pay $40 for each house and $115 for each hotel you own."], Repairs(40, 115)),
    card(["Giải nhì cuộc thi", "Beauty contest"], ["Nhận $10 tiền thưởng.", "You won second prize in a beauty contest. Collect $10."], Money(10)),
    card(["Tiền thừa kế", "Inheritance"], ["Nhận $100 tiền thừa kế.", "You inherit $100."], Money(100)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_square_card_and_token_has_both_languages() {
        for tile in BOARD {
            assert!(
                tile.names
                    .iter()
                    .chain(&tile.shorts)
                    .all(|text| !text.is_empty())
            );
        }
        for card in &CARDS {
            assert!(
                card.titles
                    .iter()
                    .chain(&card.texts)
                    .all(|text| !text.is_empty())
            );
            assert_ne!(card.titles[0], card.titles[1]);
        }
        assert_eq!(BOARD[20].names, ["Đỗ xe miễn phí", "Free Parking"]);
        assert!(TOKENS.iter().all(|(names, ..)| names[0] != names[1]));
    }
}
