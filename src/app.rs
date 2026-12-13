mod decision;
pub mod fx;
pub mod online;
mod pointer;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::audio::{Audio, Cue};
use crate::data::{BOARD, BOARD_LEN, CARDS, Card, CardId, Money, Space, TOKENS, money};
use crate::game::{
    Action, AssetAction, Deal, Event, Game, NAME_LIMIT, Phase, Seat, Settings, TradeSide,
    default_settings,
};
use crate::save;

pub use decision::{Choice, Command};
pub use pointer::{HitMap, Pointer, SetupAction, Target};

pub const RULE_ROWS: usize = 7;
pub const SETTINGS_ROWS: usize = 5;
pub const START_CASH_STEPS: [Money; 5] = [1000, 1500, 2000, 2500, 3000];
pub const ROLL_TIME: Duration = Duration::from_millis(1500);
pub const ROLL_TICK: Duration = Duration::from_millis(40);

pub struct Rolling {
    /// What to do when the dice stop; `None` reveals a state from the room.
    action: Option<Action>,
    pub started: Instant,
}

/// The title screen's menu state.
pub struct TitleMenu {
    pub selected: usize,
    pub previous: usize,
    pub opened: Instant,
    pub moved: Instant,
}

impl TitleMenu {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            selected: 0,
            previous: 0,
            opened: now,
            moved: now,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Continue,
    NewGame,
    Host,
    Join,
    Leave,
    Settings,
    Rules,
    Quit,
}

impl MenuItem {
    /// Code, title, blurb and accent colour.
    pub fn text(self) -> (&'static str, &'static str, &'static str, u32) {
        match self {
            Self::Continue => (
                tr!("CHƠI", "PLAY"),
                tr!("Chơi tiếp", "Continue"),
                tr!(
                    "Quay lại ván đang lưu, đúng chỗ bạn dừng",
                    "Back to your saved game, right where you left it"
                ),
                0x57c27a,
            ),
            Self::NewGame => (
                tr!("MỚI", "NEW"),
                tr!("Ván mới", "New game"),
                tr!(
                    "Chọn người chơi, quân cờ và luật cho bàn",
                    "Pick players, tokens and the table rules"
                ),
                0xf2c14e,
            ),
            Self::Host => (
                tr!("MỞ", "HOST"),
                tr!("Mở phòng online", "Host online game"),
                tr!(
                    "Mở phòng trên máy này; bạn bè vào qua mạng LAN hoặc tunnel",
                    "Open a room here; friends join over the LAN or a tunnel"
                ),
                0xf08a3c,
            ),
            Self::Join => (
                tr!("VÀO", "JOIN"),
                tr!("Vào phòng online", "Join online game"),
                tr!(
                    "Dán địa chỉ phòng mà chủ phòng gửi cho bạn",
                    "Paste the room address the host sent you"
                ),
                0x2bb3a3,
            ),
            Self::Leave => (
                tr!("RỜI", "LEAVE"),
                tr!("Rời phòng online", "Leave online game"),
                tr!(
                    "Quay về ván trên máy này; ghế được giữ vài phút",
                    "Back to your local game; your seat is held a few minutes"
                ),
                0xe0533d,
            ),
            Self::Settings => (
                tr!("CÀI", "SET"),
                tr!("Cài đặt", "Settings"),
                tr!(
                    "Ngôn ngữ, âm thanh, âm lượng và hoạt ảnh",
                    "Language, sound, volume and animations"
                ),
                0x4f9be0,
            ),
            Self::Rules => (
                tr!("LUẬT", "RULES"),
                tr!("Luật chơi & phím", "Rules & keys"),
                tr!(
                    "Cách mua, xây, thế chấp và giao dịch",
                    "How to buy, build, mortgage and trade"
                ),
                0x9b7be0,
            ),
            Self::Quit => (
                tr!("THOÁT", "QUIT"),
                tr!("Thoát", "Quit"),
                tr!("Ván đang chơi luôn được lưu", "Your game is always saved"),
                0xe0533d,
            ),
        }
    }
}

impl App {
    pub fn decision(&self) -> decision::Decision {
        self.game.decision()
    }
}

pub enum Modal {
    Setup {
        settings: Vec<Settings>,
        count: usize,
        selected: usize,
    },
    /// The online room before the game starts.
    Lobby,
    Board(usize),
    Deed {
        tile: Space,
        selected: usize,
    },
    Assets {
        owner: Seat,
        selected: usize,
    },
    Log(usize),
    Help(usize),
    Bid {
        target: usize,
        input: String,
    },
    Trade {
        deal: Deal,
        selected: usize,
    },
    Input {
        field: InputField,
        input: String,
    },
    Review(usize),
    Settings(usize),
    Confirm {
        action: Action,
        question: String,
    },
    Results,
}

pub enum InputField {
    Name(Seat),
    /// The room address to join.
    Address,
    /// Your own name in an online room.
    OnlineName,
    Cash(Side),
}

#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn get(self, deal: &Deal) -> &TradeSide {
        match self {
            Self::Left => &deal.left,
            Self::Right => &deal.right,
        }
    }

    fn get_mut(self, deal: &mut Deal) -> &mut TradeSide {
        match self {
            Self::Left => &mut deal.left,
            Self::Right => &mut deal.right,
        }
    }
}

#[derive(Clone, Copy)]
pub enum TradeField {
    Sender,
    Receiver,
    Cash(Side),
    Title(Side, Space),
    Card(Side, CardId),
    Send,
}

pub struct App {
    pub game: Game,
    pub tile: Space,
    pub selected: usize,
    pub modals: Vec<Modal>,
    pub message: Option<String>,
    pub save_error: Option<String>,
    pub save_path: PathBuf,
    pub pointer: Pointer,
    pub rolling: Option<Rolling>,
    pub motion: bool,
    pub fx: fx::Fx,
    /// The player clicked or browsed to a square; its deed stays on screen.
    pub pinned: bool,
    pub audio: Audio,
    pub prefs: save::Prefs,
    /// The title screen, while it is up.
    pub title: Option<TitleMenu>,
    /// The online room this window plays in, if any.
    pub net: Option<online::Online>,
    /// The local game, kept aside (and saved) while playing online.
    offline: Option<Game>,
}

impl App {
    pub fn with_audio(game: Game, save_path: PathBuf, audio: Audio, prefs: save::Prefs) -> Self {
        let fx = fx::Fx::new(&game);
        let mut app = Self {
            game,
            save_path,
            tile: 0,
            selected: 0,
            modals: vec![],
            message: None,
            save_error: None,
            pointer: Pointer::default(),
            rolling: None,
            fx,
            pinned: false,
            motion: prefs.motion,
            audio,
            prefs,
            title: None,
            net: None,
            offline: None,
        };
        app.tile = app.focused_space();
        app
    }

    pub fn menu_items(&self) -> Vec<MenuItem> {
        if self.net.is_some() {
            return vec![
                MenuItem::Continue,
                MenuItem::Leave,
                MenuItem::Settings,
                MenuItem::Rules,
                MenuItem::Quit,
            ];
        }
        let resumable = !matches!(self.game.phase, Phase::Won(_));
        let mut items = vec![];
        if resumable {
            items.push(MenuItem::Continue);
        }
        items.extend([
            MenuItem::NewGame,
            MenuItem::Host,
            MenuItem::Join,
            MenuItem::Settings,
            MenuItem::Rules,
            MenuItem::Quit,
        ]);
        items
    }

    /// Whether `seat` is played from this window (and not by a bot or someone online).
    pub fn local(&self, seat: Seat) -> bool {
        match &self.net {
            Some(net) => net.seat == Some(seat),
            None => !self.game.players[seat].settings.bot,
        }
    }

    pub fn open_title(&mut self) {
        self.modals.clear();
        self.pointer.cancel();
        self.title = Some(TitleMenu::new());
    }

    /// Runs a title-menu entry; false quits.
    pub fn choose(&mut self, index: usize) -> bool {
        let Some(&item) = self.menu_items().get(index) else {
            return true;
        };
        self.sound(Cue::Click);
        match item {
            MenuItem::Continue => {
                self.title = None;
                if self.net.as_ref().is_some_and(|net| !net.started) {
                    self.modals.push(Modal::Lobby);
                }
            }
            MenuItem::NewGame => {
                self.title = None;
                self.open_setup();
            }
            MenuItem::Host => {
                // The room opens at once; players name themselves as they join.
                self.host_online(self.prefs.rules);
            }
            MenuItem::Join => {
                let input = self.prefs.address.clone();
                self.modals.push(Modal::Input {
                    field: InputField::Address,
                    input,
                });
            }
            MenuItem::Leave => {
                self.leave_online();
                self.open_title();
            }
            MenuItem::Settings => self.modals.push(Modal::Settings(0)),
            MenuItem::Rules => self.modals.push(Modal::Help(0)),
            MenuItem::Quit => return false,
        }
        true
    }

    fn title_key(&mut self, key: KeyEvent) -> bool {
        let count = self.menu_items().len();
        let Some(menu) = self.title.as_mut() else {
            return true;
        };
        match key.code {
            KeyCode::Up | KeyCode::Down => {
                menu.previous = menu.selected;
                shift(&mut menu.selected, count, direction(key.code));
                menu.moved = Instant::now();
                self.sound(Cue::Step);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let index = menu.selected;
                return self.choose(index);
            }
            KeyCode::Char('g' | 'G') => {
                crate::lang::set_en(!crate::lang::en());
                self.save();
            }
            KeyCode::Char('q' | 'Q') | KeyCode::Esc => return false,
            _ => {}
        }
        true
    }

    /// True when the next move is not this window's to make.
    pub fn bot_turn(&self) -> bool {
        match &self.net {
            Some(_) => !matches!(self.game.phase, Phase::Won(_)) && !self.local(self.game.actor()),
            None => {
                !matches!(self.game.phase, Phase::Opening | Phase::Won(_))
                    && self.game.players[self.game.actor()].settings.bot
            }
        }
    }

    pub fn bot_step(&mut self) {
        if let Some(action) = self.game.bot_action() {
            self.activate(action);
        }
    }

    pub fn sound(&self, cue: Cue) {
        if self.prefs.sound {
            self.audio.play(cue, self.prefs.volume);
        }
    }

    /// No pop-up is waiting and the one on screen has been seen: bots may move.
    pub fn calm(&self) -> bool {
        match self.fx.popups.front() {
            None => true,
            Some(popup) => {
                self.fx.popups.len() == 1
                    && popup
                        .shown
                        .is_some_and(|at| self.fx.age(at) >= 1.2 && popup.card.is_none())
            }
        }
    }

    fn activate(&mut self, action: Action) {
        if matches!(action, Action::Start | Action::Roll | Action::Utility) {
            self.sound(Cue::Dice);
        }
        if self.motion && matches!(action, Action::Start | Action::Roll | Action::Utility) {
            self.rolling = Some(Rolling {
                action: Some(action),
                started: Instant::now(),
            });
        } else {
            self.perform(action);
        }
    }

    pub fn finish_roll(&mut self) {
        match self.rolling.take() {
            Some(Rolling {
                action: Some(action),
                ..
            }) => {
                self.perform(action);
            }
            Some(_) => self.release_pending(),
            None => {}
        }
    }

    pub fn save(&mut self) {
        // Online, the room keeps the game; this window keeps its own local one.
        let game = self.offline.as_ref().unwrap_or(&self.game);
        self.save_error = save::write(&self.save_path, game, &self.prefs)
            .err()
            .map(|err| {
                tr!(
                    format!("Chưa lưu được ván: {err}"),
                    format!("Could not save the game: {err}")
                )
            });
    }

    fn focused_space(&self) -> Space {
        match &self.game.phase {
            Phase::Auction(auction) => auction.targets(self.game.actor())[0],
            Phase::Transfer { tile, .. } => *tile,
            _ => self.game.players[self.game.actor()].pos,
        }
    }

    /// Advances presentation animations; true while anything moves.
    pub fn tick(&mut self) -> bool {
        let moving = self.fx.tick(&self.game, self.motion);
        for cue in std::mem::take(&mut self.fx.sounds) {
            self.sound(cue);
        }
        moving
    }

    pub fn walking(&self) -> bool {
        self.fx.walk.is_some()
    }

    fn perform(&mut self, action: Action) -> bool {
        self.pointer.cancel();
        if self.net.is_some() {
            self.send_action(action);
            return true;
        }
        let before: Vec<_> = self
            .game
            .players
            .iter()
            .map(|p| (p.pos, p.jail.is_some()))
            .collect();
        let previous = std::mem::discriminant(&self.game.phase);
        let keep_tile = matches!(action, Action::Manage { .. });
        match self.game.dispatch(action, || {
            std::array::from_fn(|_| rand::random_range(1..=6))
        }) {
            Ok(()) => {
                let events = std::mem::take(&mut self.game.events);
                self.fx.push_events(&self.game, events);
                self.show_moves(&before);
                if previous != std::mem::discriminant(&self.game.phase) {
                    self.modals.clear();
                }
                if !keep_tile || previous != std::mem::discriminant(&self.game.phase) {
                    self.tile = self.focused_space();
                    self.pinned = false;
                }
                self.selected = 0;
                self.message = None;
                self.save();
                true
            }
            Err(error) => {
                self.message = Some(error.into());
                false
            }
        }
    }

    /// Shows a state that the room decided, as if it had been played here.
    fn install(&mut self, game: Game, events: Vec<Event>) {
        let before: Vec<_> = self
            .game
            .players
            .iter()
            .map(|p| (p.pos, p.jail.is_some()))
            .collect();
        let previous = std::mem::discriminant(&self.game.phase);
        let actor = self.game.actor();
        self.game = game;
        self.fx.push_events(&self.game, events);
        self.show_moves(&before);
        let changed =
            previous != std::mem::discriminant(&self.game.phase) || actor != self.game.actor();
        if changed {
            self.modals.retain(|modal| {
                matches!(modal, Modal::Settings(_) | Modal::Help(_) | Modal::Log(_))
            });
            self.tile = self.focused_space();
            self.pinned = false;
            self.selected = 0;
        }
        self.pointer.cancel();
    }

    /// Animates the pawn that moved between `before` and now.
    fn show_moves(&mut self, before: &[(Space, bool)]) {
        if self.motion && before.len() == self.game.players.len() {
            let moved = self
                .game
                .players
                .iter()
                .enumerate()
                .find(|(seat, p)| p.pos != before[*seat].0 && !p.out);
            if let Some((seat, player)) = moved {
                let jailed = player.jail.is_some() && !before[seat].1;
                self.fx.walk(seat, before[seat].0, player.pos, jailed);
            }
        }
    }

    fn run_choice(&mut self, command: Command) {
        match command {
            Command::Act(action) => {
                self.activate(action);
            }
            Command::Confirm { action, question } => {
                self.modals.push(Modal::Confirm { action, question })
            }
            Command::Bid => self.modals.push(Modal::Bid {
                target: 0,
                input: String::new(),
            }),
            Command::Review => self.modals.push(Modal::Review(0)),
            Command::Assets => {
                let owner = self.game.actor();
                self.modals.push(Modal::Assets { owner, selected: 0 });
            }
            Command::Setup if self.net.is_none() => self.open_setup(),
            Command::Setup => self.open_title(),
            Command::Results => self.modals.push(Modal::Results),
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> bool {
        self.pointer.cancel();
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        if self.title.is_some() && self.modals.is_empty() {
            return self.title_key(key);
        }
        if self.modals.is_empty() {
            match key.code {
                KeyCode::Char('q' | 'Q') => return false,
                KeyCode::Char('g' | 'G') => {
                    crate::lang::set_en(!crate::lang::en());
                    self.save();
                    return true;
                }
                KeyCode::Char('f' | 'F') => {
                    self.motion = !self.motion;
                    self.finish_roll();
                    return true;
                }
                KeyCode::Esc if self.rolling.is_some() => {
                    self.finish_roll();
                    return true;
                }
                KeyCode::Esc if !self.fx.popups.is_empty() && !self.fx.held(&self.game) => {
                    self.fx.dismiss();
                    return true;
                }
                // Enter hurries along whatever is animating before it acts.
                KeyCode::Enter if self.rolling.is_some() => {
                    self.finish_roll();
                    return true;
                }
                // At the GO pause Enter only skips the pause (and its
                // pop-up); the pawn still walks the remaining squares.
                KeyCode::Enter if self.fx.skip_go_pause() => {
                    return true;
                }
                KeyCode::Enter if self.walking() => {
                    self.fx.walk = None;
                    return true;
                }
                KeyCode::Enter
                    if self
                        .fx
                        .popups
                        .front()
                        .is_some_and(|popup| popup.shown.is_some())
                        && !self.fx.held(&self.game) =>
                {
                    self.fx.dismiss();
                    return true;
                }
                KeyCode::Esc if !self.pinned && self.pointer.drag.is_none() => {
                    self.open_title();
                    return true;
                }
                _ => {}
            }
        }
        if self.rolling.is_some() {
            return true;
        }
        self.message = None;
        if !self.modals.is_empty() {
            self.modal_key(key);
        } else {
            match key.code {
                KeyCode::Up | KeyCode::Down => {
                    self.pinned = true;
                    shift(&mut self.tile, BOARD_LEN, direction(key.code));
                }
                KeyCode::Esc => {
                    self.pinned = false;
                    self.tile = self.focused_space();
                }
                KeyCode::Home => {
                    self.pinned = false;
                    self.tile = self.focused_space();
                }
                KeyCode::Char('b' | 'B') => self.modals.push(Modal::Board(self.tile)),
                KeyCode::Char('i' | 'I') => self.open_deed(self.tile),
                KeyCode::Char('m' | 'M') => {
                    let actor = self.game.actor();
                    let owner = self.human_manager(Some(actor)).unwrap_or(actor);
                    self.modals.push(Modal::Assets { owner, selected: 0 });
                }
                KeyCode::Char('t' | 'T') => self.open_trade(None),
                KeyCode::Char('l' | 'L') => self.modals.push(Modal::Log(0)),
                KeyCode::Char('?') => self.modals.push(Modal::Help(0)),
                KeyCode::Char('n' | 'N') if self.net.is_none() => self.open_setup(),
                KeyCode::Char('o' | 'O') => self.modals.push(Modal::Settings(0)),
                KeyCode::Left | KeyCode::Right if !self.bot_turn() => {
                    let count = self.decision().choices.len();
                    shift(&mut self.selected, count, direction(key.code));
                }
                KeyCode::Enter if !self.bot_turn() => {
                    if let Some(choice) = self.decision().choices.into_iter().nth(self.selected) {
                        self.run_choice(choice.1);
                    }
                }
                KeyCode::Char(digit @ '1'..='9') if !self.bot_turn() => {
                    let index = digit as usize - '1' as usize;
                    if let Some(choice) = self.decision().choices.into_iter().nth(index) {
                        self.selected = index;
                        self.sound(Cue::Click);
                        self.run_choice(choice.1);
                    }
                }
                KeyCode::Char(' ')
                    if !self.bot_turn() && matches!(self.game.phase, Phase::Moving { .. }) =>
                {
                    self.perform(Action::Step);
                }
                _ => {}
            }
        }
        true
    }

    fn modal_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            if matches!(self.modals.last(), Some(Modal::Lobby)) {
                self.leave_online();
                self.open_title();
                return;
            }
            self.modals.pop();
            return;
        }
        let code = key.code;
        // Table rules sit below the seats in the new-game form.
        if let Some(Modal::Setup {
            count, selected, ..
        }) = self.modals.last()
            && *selected > *count
        {
            let rule = *selected - *count - 1;
            match code {
                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') => {
                    self.adjust_rule(rule, if code == KeyCode::Left { -1 } else { 1 });
                    self.save();
                    return;
                }
                KeyCode::Char('n' | 'N') => return,
                _ => {}
            }
        }
        if let Some(Modal::Settings(row)) = self.modals.last() {
            let row = *row;
            match code {
                KeyCode::Up | KeyCode::Down => {
                    if let Some(Modal::Settings(row)) = self.modals.last_mut() {
                        shift(row, SETTINGS_ROWS, direction(code));
                    }
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') | KeyCode::Enter => {
                    self.adjust_setting(row, if code == KeyCode::Left { -1 } else { 1 });
                }
                _ => {}
            }
            return;
        }
        // Worked out before the dialog is borrowed for editing.
        let deed_choices = match self.modals.last() {
            Some(Modal::Deed { tile, .. }) => deed_actions(self, *tile),
            _ => vec![],
        };
        let senders: Vec<Seat> = self
            .game
            .active()
            .filter(|&id| self.game.can_offer(id) && self.local(id))
            .collect();
        match self.modals.last_mut().unwrap() {
            Modal::Setup {
                settings,
                count,
                selected,
            } => match code {
                KeyCode::Up | KeyCode::Down => {
                    shift(selected, *count + 1 + RULE_ROWS, direction(code))
                }
                KeyCode::Left | KeyCode::Right if *selected == 0 => {
                    *count = (*count)
                        .saturating_add_signed(direction(code))
                        .clamp(2, TOKENS.len());
                }
                KeyCode::Left | KeyCode::Right => {
                    let seat = *selected - 1;
                    let mut token = settings[seat].token;
                    shift(&mut token, TOKENS.len(), direction(code));
                    let other = settings.iter().position(|p| p.token == token).unwrap();
                    settings[other].token = settings[seat].token;
                    settings[seat].token = token;
                }
                KeyCode::Char(' ') if *selected > 0 => {
                    settings[*selected - 1].bot = !settings[*selected - 1].bot
                }
                KeyCode::Char('n' | 'N') if *selected > 0 => {
                    let seat = *selected - 1;
                    let input = settings[seat].name.clone();
                    self.modals.push(Modal::Input {
                        field: InputField::Name(seat),
                        input,
                    });
                }
                KeyCode::Enter => {
                    if settings[..*count].iter().all(|config| config.bot) {
                        self.message = Some(
                            tr!(
                                "Chọn ít nhất một người chơi thật.",
                                "Choose at least one human player."
                            )
                            .into(),
                        );
                    } else {
                        self.game = Game::with_rules(settings[..*count].to_vec(), self.prefs.rules);
                        self.fx = fx::Fx::new(&self.game);
                        self.tile = 0;
                        self.selected = 0;
                        self.modals.clear();
                        self.save();
                    }
                }
                _ => {}
            },
            Modal::Board(tile) => {
                if code == KeyCode::Enter {
                    let tile = *tile;
                    self.tile = tile;
                    self.open_deed(tile);
                } else {
                    navigate(tile, BOARD_LEN, code);
                }
            }
            Modal::Deed { selected, .. } => {
                let choices = deed_choices;
                if code == KeyCode::Enter {
                    if let Some(choice) = choices.into_iter().nth(*selected) {
                        *selected = 0;
                        self.run_choice(choice.1);
                    }
                } else {
                    navigate(selected, choices.len(), code);
                }
            }
            Modal::Assets { owner, selected } => {
                let ids: Vec<_> = self.game.asset_ids(*owner).collect();
                match code {
                    KeyCode::Left | KeyCode::Right => {
                        shift(owner, self.game.players.len(), direction(code));
                        *selected = 0;
                    }
                    KeyCode::Enter => {
                        if let Some(&tile) = ids.get(*selected) {
                            self.open_deed(tile);
                        }
                    }
                    KeyCode::Char('t' | 'T') => {
                        let owner = *owner;
                        self.open_trade(Some(owner));
                    }
                    _ => navigate(selected, ids.len(), code),
                }
            }
            Modal::Settings(_) => {}
            Modal::Lobby => {
                use crate::net::wire::ClientMsg;
                match code {
                    KeyCode::Enter => self.start_room(),
                    KeyCode::Char('n' | 'N') => {
                        if let Some(seat) = self.lobby_seat() {
                            let input = seat.name.clone();
                            self.modals.push(Modal::Input {
                                field: InputField::OnlineName,
                                input,
                            });
                        }
                    }
                    KeyCode::Left | KeyCode::Right => {
                        self.lobby_send(ClientMsg::Token(code == KeyCode::Right))
                    }
                    KeyCode::Char('+' | '=') => self.lobby_send(ClientMsg::AddBot),
                    KeyCode::Char('-' | '_') => self.lobby_send(ClientMsg::RemoveBot),
                    _ => {}
                }
            }
            Modal::Log(offset) => scroll(offset, code, self.game.history.len().saturating_sub(1)),
            Modal::Help(offset) => scroll(offset, code, 60),
            Modal::Review(offset) => {
                if matches!(code, KeyCode::Char('y' | 'Y' | 'n' | 'N')) {
                    self.perform(Action::Reply(matches!(code, KeyCode::Char('y' | 'Y'))));
                } else {
                    scroll(offset, code, 60);
                }
            }
            Modal::Confirm { action, .. } => {
                if code == KeyCode::Enter {
                    let action = action.clone();
                    self.modals.pop();
                    self.perform(action);
                }
            }
            Modal::Bid { target, input } => {
                let Phase::Auction(auction) = &self.game.phase else {
                    return;
                };
                let targets = auction.targets(self.game.actor());
                match code {
                    KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                        shift(target, targets.len(), direction(code));
                    }
                    KeyCode::Enter => {
                        let target = targets[*target];
                        let amount = if input.is_empty() {
                            Some(auction.minimum())
                        } else {
                            input.parse::<Money>().ok()
                        };
                        if let Some(amount) = amount {
                            if self.perform(Action::Bid { amount, target }) {
                                self.modals.clear();
                            }
                        } else {
                            self.message = Some(
                                tr!("Nhập một số tiền hợp lệ.", "Enter a valid amount.").into(),
                            );
                        }
                    }
                    _ => edit(input, key, 16, true),
                }
            }
            Modal::Trade { deal, selected } => {
                let rows = trade_rows(&self.game, deal);
                match (code, rows[*selected].0) {
                    (KeyCode::Left | KeyCode::Right, TradeField::Sender) => {
                        let a = cycle_seat(&senders, deal.a, direction(code));
                        if a != deal.a {
                            let b = if a == deal.b { deal.a } else { deal.b };
                            *deal = Deal::new(a, b);
                            *selected = 0;
                        }
                    }
                    (KeyCode::Left | KeyCode::Right, TradeField::Receiver) => {
                        let partners: Vec<_> =
                            self.game.active().filter(|&id| id != deal.a).collect();
                        let b = cycle_seat(&partners, deal.b, direction(code));
                        if b != deal.b {
                            deal.b = b;
                            deal.right = TradeSide::default();
                        }
                    }
                    (KeyCode::Enter, TradeField::Cash(side)) => {
                        let current = side.get(deal).cash;
                        let input = if current == 0 {
                            String::new()
                        } else {
                            current.to_string()
                        };
                        self.modals.push(Modal::Input {
                            field: InputField::Cash(side),
                            input,
                        });
                    }
                    (KeyCode::Enter | KeyCode::Char(' '), TradeField::Title(side, id)) => {
                        toggle(&mut side.get_mut(deal).titles, id)
                    }
                    (KeyCode::Enter | KeyCode::Char(' '), TradeField::Card(side, id)) => {
                        toggle(&mut side.get_mut(deal).cards, id)
                    }
                    (KeyCode::Enter, TradeField::Send) => {
                        let deal = deal.clone();
                        self.perform(Action::Offer(deal));
                    }
                    _ => navigate(selected, rows.len(), code),
                }
            }
            Modal::Input { field, input } => {
                if code == KeyCode::Enter {
                    let Modal::Input { field, input } = self.modals.pop().unwrap() else {
                        unreachable!()
                    };
                    match (field, self.modals.last_mut()) {
                        (InputField::Name(seat), Some(Modal::Setup { settings, .. })) => {
                            settings[seat].name = input
                        }
                        (InputField::OnlineName, _) => {
                            self.lobby_send(crate::net::wire::ClientMsg::Rename(input))
                        }
                        (InputField::Address, _) => {
                            if let Err(error) = self.join_online(&input) {
                                self.modals.push(Modal::Input {
                                    field: InputField::Address,
                                    input,
                                });
                                self.message = Some(error);
                            }
                        }
                        (InputField::Cash(side), Some(Modal::Trade { deal, .. })) => {
                            let seat = match side {
                                Side::Left => deal.a,
                                Side::Right => deal.b,
                            };
                            let cash = if input.is_empty() {
                                Some(0)
                            } else {
                                input.parse::<Money>().ok()
                            };
                            if let Some(cash) =
                                cash.filter(|cash| *cash <= self.game.players[seat].cash)
                            {
                                side.get_mut(deal).cash = cash;
                            } else {
                                self.modals.push(Modal::Input {
                                    field: InputField::Cash(side),
                                    input,
                                });
                                self.message = Some(tr!(
                                    format!("Bạn chỉ có {}.", money(self.game.players[seat].cash)),
                                    format!(
                                        "You only have {}.",
                                        money(self.game.players[seat].cash)
                                    )
                                ));
                            }
                        }
                        _ => unreachable!(),
                    }
                } else {
                    let numeric = matches!(field, InputField::Cash(_));
                    let limit = match field {
                        InputField::Cash(_) => 16,
                        InputField::Address => 200,
                        InputField::Name(_) | InputField::OnlineName => NAME_LIMIT,
                    };
                    edit(input, key, limit, numeric);
                }
            }
            Modal::Results => {}
        }
    }

    fn open_setup(&mut self) {
        let mut settings = default_settings();
        let count = self.game.players.len();
        for (id, player) in self.game.players.iter().enumerate() {
            settings[id] = player.settings.clone();
        }
        let used: Vec<_> = settings[..count].iter().map(|p| p.token).collect();
        for (seat, token) in settings[count..]
            .iter_mut()
            .zip((0..TOKENS.len()).filter(|id| !used.contains(id)))
        {
            seat.token = token;
        }
        self.modals.push(Modal::Setup {
            settings,
            count,
            selected: 0,
        });
    }

    /// Steps one table rule; `delta` is ±1.
    pub fn adjust_rule(&mut self, rule: usize, delta: isize) {
        let rules = &mut self.prefs.rules;
        match rule {
            0 => rules.land_upgrade = !rules.land_upgrade,
            1 => rules.set_build = !rules.set_build,
            2 => rules.jackpot = !rules.jackpot,
            3 => rules.double_go = !rules.double_go,
            4 => rules.skip = !rules.skip,
            5 => rules.pass_out = !rules.pass_out,
            _ => {
                let at = START_CASH_STEPS
                    .iter()
                    .position(|&cash| cash == rules.start_cash)
                    .unwrap_or(1);
                let next = (at as isize + delta).rem_euclid(START_CASH_STEPS.len() as isize);
                rules.start_cash = START_CASH_STEPS[next as usize];
            }
        }
        // At least one way to build must stay open.
        if !rules.land_upgrade && !rules.set_build {
            if rule == 0 {
                rules.set_build = true;
            } else {
                rules.land_upgrade = true;
            }
        }
    }

    /// Steps one preference in the settings dialog; `delta` is ±1.
    pub fn adjust_setting(&mut self, row: usize, delta: isize) {
        let was_sound = self.prefs.sound;
        match row {
            0 => crate::lang::set_en(!crate::lang::en()),
            1 => self.prefs.sound = !self.prefs.sound,
            2 => {
                self.prefs.volume = (self.prefs.volume as isize + delta * 10).clamp(0, 100) as u8;
                self.prefs.sound = self.prefs.volume > 0;
            }
            3 => {
                self.motion = !self.motion;
                self.prefs.motion = self.motion;
                self.finish_roll();
            }
            _ => {
                self.modals.pop();
                return;
            }
        }
        if self.prefs.sound != was_sound {
            // Rebuilding the audio is the only way to start/stop the
            // music loop mixed into the device.
            self.audio = Audio::new(!self.prefs.sound);
        }
        self.sound(Cue::Click);
        self.save();
    }

    fn open_deed(&mut self, tile: Space) {
        self.modals.push(Modal::Deed { tile, selected: 0 });
    }

    fn human_manager(&self, preferred: Option<Seat>) -> Option<Seat> {
        let allowed = |id: Seat| self.game.can_manage(id) && self.local(id);
        preferred
            .filter(|&id| allowed(id))
            .or_else(|| self.game.active().find(|&id| allowed(id)))
    }

    fn human_offerer(&self, preferred: Option<Seat>) -> Option<Seat> {
        let allowed = |id: Seat| self.game.can_offer(id) && self.local(id);
        preferred
            .filter(|&id| allowed(id))
            .or_else(|| self.game.active().find(|&id| allowed(id)))
    }

    fn open_trade(&mut self, preferred: Option<Seat>) {
        if let Some(a) = self.human_offerer(preferred.or(Some(self.game.actor())))
            && let Some(b) = self.game.active().find(|&id| id != a)
        {
            self.modals.push(Modal::Trade {
                deal: Deal::new(a, b),
                selected: 0,
            });
        } else {
            self.message = Some(
                tr!(
                    "Chưa thể giao dịch ở bước hiện tại.",
                    "You can't trade right now."
                )
                .into(),
            );
        }
    }
}

pub fn deed_actions(app: &App, tile: Space) -> Vec<Choice> {
    let game = &app.game;
    let Some(player) = game.titles[tile].owner.filter(|&id| app.local(id)) else {
        return vec![];
    };
    let assets = game.assets(tile, player);
    let act = |action| {
        Command::Act(Action::Manage {
            player,
            tile,
            action,
        })
    };
    let mut choices = vec![];
    if let Some(kind) = assets.build {
        let land = BOARD[tile];
        let cost = land.group().unwrap().cost();
        choices.push((
            tr!(
                format!("Xây {} · −{}", kind.label(), money(cost)),
                format!("Build {} · −{}", kind.label(), money(cost))
            ),
            act(AssetAction::Build),
        ));
    }
    let land = BOARD[tile];
    let manage = |action| Action::Manage {
        player,
        tile,
        action,
    };
    let rent = |level: usize| match land.kind {
        crate::data::Kind::Street(group, rents) => {
            rents[level]
                * if level == 0 && game.owns_group(group, player) {
                    2
                } else {
                    1
                }
        }
        _ => 0,
    };
    if let Some(amount) = assets.sell {
        let level = game.titles[tile].level();
        let hotel = level == 5;
        choices.push((
            if hotel {
                tr!(format!("Bán khách sạn · +{}", money(amount)), format!("Sell hotel · +{}", money(amount)))
            } else {
                tr!(format!("Bán nhà · +{}", money(amount)), format!("Sell house · +{}", money(amount)))
            },
            Command::Confirm {
                action: manage(AssetAction::Sell),
                question: if hotel {
                    tr!(
                        format!(
                            "Bán khách sạn ở {} để nhận {}?\nÔ này về lại 4 nhà; tiền thuê giảm từ {} xuống {}.",
                            land.name(), money(amount), money(rent(5)), money(rent(4))
                        ),
                        format!(
                            "Sell the hotel on {} for {}?\nIt goes back to 4 houses; rent falls from {} to {}.",
                            land.name(), money(amount), money(rent(5)), money(rent(4))
                        )
                    )
                } else {
                    tr!(
                        format!(
                            "Bán 1 nhà ở {} để nhận {}?\nCòn {} nhà; tiền thuê giảm từ {} xuống {}.",
                            land.name(), money(amount), level - 1, money(rent(level)), money(rent(level - 1))
                        ),
                        format!(
                            "Sell a house on {} for {}?\n{} left; rent falls from {} to {}.",
                            land.name(), money(amount),
                            match level - 1 { 0 => "No houses".to_owned(), 1 => "1 house".to_owned(), n => format!("{n} houses") },
                            money(rent(level)), money(rent(level - 1))
                        )
                    )
                },
            },
        ));
    }
    if let Some(amount) = assets.sell_outright {
        choices.push((
            tr!(
                format!("Bán cả căn · +{}", money(amount)),
                format!("Sell whole property · +{}", money(amount))
            ),
            Command::Confirm {
                action: manage(AssetAction::SellOutright),
                question: tr!(
                    format!(
                        "Bán cả {} (đất và {} công trình) cho ngân hàng để nhận {}?\nĐất trống quay về ngân hàng để người khác mua lại. Bán lẻ từng nhà cộng thế chấp cũng được ngần ấy.",
                        land.name(),
                        game.titles[tile].level(),
                        money(amount)
                    ),
                    format!(
                        "Sell {} with its {} buildings to the bank for {}?\nThe bare land goes back for the next buyer. Selling piece by piece reaches the same total.",
                        land.name(),
                        game.titles[tile].level(),
                        money(amount)
                    )
                ),
            },
        ));
    }
    if let Some(amount) = assets.mortgage {
        choices.push((
            tr!(format!("Thế chấp · +{}", money(amount)), format!("Mortgage · +{}", money(amount))),
            Command::Confirm {
                action: manage(AssetAction::Mortgage),
                question: tr!(
                    format!(
                        "Thế chấp {} để nhận {}?\nTrong lúc thế chấp ô này không thu tiền thuê. Chuộc lại tốn {}.",
                        land.name(), money(amount), money(land.redemption())
                    ),
                    format!(
                        "Mortgage {} for {}?\nIt collects no rent while mortgaged. Unmortgaging costs {}.",
                        land.name(), money(amount), money(land.redemption())
                    )
                ),
            },
        ));
    }
    if let Some(amount) = assets.redeem {
        choices.push((
            tr!(
                format!("Chuộc · −{}", money(amount)),
                format!("Unmortgage · −{}", money(amount))
            ),
            act(AssetAction::Redeem),
        ));
    }
    if let Some(amount) = assets.clear {
        choices.push((tr!(format!("Bán cả nhóm · +{}", money(amount)), format!("Sell the set · +{}", money(amount))), Command::Confirm {
            action: Action::Manage { player, tile, action: AssetAction::Clear },
            question: tr!(format!("Ngân hàng thiếu nhà để đổi lấy khách sạn. Bán toàn bộ công trình trong nhóm để nhận {}?", money(amount)), format!("The bank is out of houses to swap for the hotel. Sell every building in the set for {}?", money(amount))),
        }));
    }
    choices
}

pub fn trade_rows(game: &Game, deal: &Deal) -> Vec<(TradeField, String)> {
    let mut rows = vec![];
    for (player, side, selector) in [
        (deal.a, Side::Left, TradeField::Sender),
        (deal.b, Side::Right, TradeField::Receiver),
    ] {
        let label = if matches!(side, Side::Left) {
            tr!("Người đề nghị", "Offered by")
        } else {
            tr!("Người nhận", "Offered to")
        };
        rows.push((
            selector,
            format!("{label}: ‹ {} ›", game.players[player].name()),
        ));
        let part = side.get(deal);
        rows.push((
            TradeField::Cash(side),
            tr!(
                format!(
                    "  Tiền trao: {}  (có {})",
                    money(part.cash),
                    money(game.players[player].cash)
                ),
                format!(
                    "  Cash: {}  (has {})",
                    money(part.cash),
                    money(game.players[player].cash)
                )
            ),
        ));
        for id in game.tradeable(player) {
            let note = if game.titles[id].mortgaged {
                tr!(" · thế chấp", " · mortgaged")
            } else {
                ""
            };
            rows.push((
                TradeField::Title(side, id),
                format!(
                    "  [{}] {}{note}",
                    mark(part.titles.contains(&id)),
                    BOARD[id].name()
                ),
            ));
        }
        for &id in &game.players[player].cards {
            rows.push((
                TradeField::Card(side, id),
                format!(
                    "  [{}] {} · {}",
                    mark(part.cards.contains(&id)),
                    CARDS[id].title(),
                    Card::deck(id).label()
                ),
            ));
        }
    }
    rows.push((TradeField::Send, tr!("Gửi đề nghị", "Send offer").into()));
    rows
}

fn mark(selected: bool) -> char {
    if selected { '×' } else { ' ' }
}

fn shift(index: &mut usize, count: usize, by: isize) {
    if count != 0 {
        *index = (*index as isize + by).rem_euclid(count as isize) as usize;
    }
}

fn direction(code: KeyCode) -> isize {
    if matches!(code, KeyCode::Up | KeyCode::Left) {
        -1
    } else {
        1
    }
}

fn navigate(index: &mut usize, count: usize, code: KeyCode) {
    match code {
        KeyCode::Up | KeyCode::Down => shift(index, count, direction(code)),
        KeyCode::PageUp => *index = index.saturating_sub(8),
        KeyCode::PageDown => *index = (*index + 8).min(count.saturating_sub(1)),
        KeyCode::Home => *index = 0,
        KeyCode::End => *index = count.saturating_sub(1),
        _ => {}
    }
}

fn scroll(offset: &mut usize, code: KeyCode, max: usize) {
    match code {
        KeyCode::Up => *offset = offset.saturating_sub(1),
        KeyCode::Down => *offset = (*offset + 1).min(max),
        KeyCode::PageUp => *offset = offset.saturating_sub(6),
        KeyCode::PageDown => *offset = (*offset + 6).min(max),
        KeyCode::Home => *offset = 0,
        KeyCode::End => *offset = max,
        _ => {}
    }
}

fn cycle_seat(seats: &[Seat], seat: Seat, direction: isize) -> Seat {
    let mut index = seats.iter().position(|&id| id == seat).unwrap();
    shift(&mut index, seats.len(), direction);
    seats[index]
}

fn toggle<T: Copy + PartialEq>(selected: &mut Vec<T>, value: T) {
    if let Some(index) = selected.iter().position(|id| *id == value) {
        selected.remove(index);
    } else {
        selected.push(value);
    }
}

fn edit(input: &mut String, key: KeyEvent, limit: usize, numeric: bool) {
    match key.code {
        KeyCode::Backspace => {
            input.pop();
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => input.clear(),
        KeyCode::Char(ch)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                && !ch.is_control()
                && (!numeric || ch.is_ascii_digit())
                && input.chars().count() < limit =>
        {
            input.push(ch)
        }
        _ => {}
    }
}
