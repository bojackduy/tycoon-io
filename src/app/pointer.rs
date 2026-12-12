use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::data::{BOARD_LEN, Money, Space, TOKENS};
use crate::game::{Action, Phase, Seat};

use super::{App, InputField, Modal, Side, TradeField, deed_actions, trade_rows};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Key(KeyCode),
    Tile(Space),
    Turn(usize),
    Deed(Space, usize),
    Assets(Seat),
    Row(usize, Option<KeyCode>),
    Amount(Money),
    Setup(SetupAction),
    /// The pop-up card: a click dismisses it.
    Popup,
    /// A title-menu entry.
    Menu(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupAction {
    Count(isize),
    Toggle,
    Name,
    Start,
}

pub struct HitMap {
    tiles: [Rect; BOARD_LEN],
    controls: Vec<(Rect, Target)>,
    /// The large standing pawn counts as its square, so it can be grabbed.
    pawn: Option<(Space, Rect)>,
}

impl Default for HitMap {
    fn default() -> Self {
        Self {
            tiles: [Rect::ZERO; BOARD_LEN],
            controls: vec![],
            pawn: None,
        }
    }
}

impl HitMap {
    pub fn tile(&mut self, id: Space, area: Rect) {
        self.tiles[id] = area;
    }

    pub fn control(&mut self, area: Rect, target: Target) {
        if area.width > 0 && area.height > 0 {
            self.controls.push((area, target));
        }
    }

    pub fn pawn(&mut self, id: Space, area: Rect) {
        self.pawn = Some((id, area));
    }

    pub fn space_at(&self, point: Position) -> Option<Space> {
        self.tiles
            .iter()
            .position(|rect| rect.contains(point))
            .or_else(|| {
                self.pawn
                    .and_then(|(id, rect)| rect.contains(point).then_some(id))
            })
    }

    fn target_at(&self, point: Position) -> Option<Target> {
        self.controls
            .iter()
            .rev()
            .find_map(|(rect, target)| rect.contains(point).then_some(*target))
            .or_else(|| self.space_at(point).map(Target::Tile))
    }
}

#[derive(Default)]
pub struct Pointer {
    pub point: Option<Position>,
    pub held: Option<Target>,
    pub drag: Option<Drag>,
}

impl Pointer {
    pub fn cancel(&mut self) {
        self.held = None;
        self.drag = None;
    }
}

pub struct Drag {
    pub from: Space,
    pub steps: u8,
    pub valid: bool,
    pub moved: bool,
    last: Position,
}

impl Drag {
    fn new(from: Space, at: Position) -> Self {
        Self {
            from,
            steps: 0,
            valid: true,
            moved: false,
            last: at,
        }
    }

    fn track(&mut self, to: Position, hits: &HitMap, limit: u8) {
        let from = std::mem::replace(&mut self.last, to);
        let dx = i64::from(to.x) - i64::from(from.x);
        let dy = i64::from(to.y) - i64::from(from.y);
        let distance = dx.abs().max(dy.abs());
        self.moved |= distance != 0;
        // Terminals can coalesce mouse motion; check the cells crossed between reports.
        for i in 1..=distance.max(1) {
            let x = i64::from(from.x) + dx * i / distance.max(1);
            let y = i64::from(from.y) + dy * i / distance.max(1);
            // Empty felt between the standing pawn and the squares is neutral.
            let Some(tile) = hits.space_at(Position::new(x as u16, y as u16)) else {
                continue;
            };
            let steps = ((tile + BOARD_LEN - self.from) % BOARD_LEN) as u8;
            self.valid = steps <= limit && steps.abs_diff(self.steps) <= 1;
            if self.valid {
                self.steps = steps;
            }
        }
        // A release must land on a square.
        self.valid &= hits.space_at(to).is_some();
    }
}

impl App {
    pub fn mouse(&mut self, event: MouseEvent, hits: &HitMap) -> bool {
        let point = Position::new(event.column, event.row);
        self.pointer.point = Some(point);
        let target = hits.target_at(point);
        if let (Some(Target::Menu(index)), Some(menu)) = (target, self.title.as_mut())
            && menu.selected != index
            && self.modals.is_empty()
        {
            menu.previous = menu.selected;
            menu.selected = index;
            menu.moved = std::time::Instant::now();
        }
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.pointer.cancel();
                self.pointer.held = target;
                if let Some(Target::Tile(tile)) = target
                    && self.modals.is_empty()
                    && !self.bot_turn()
                    && matches!(self.game.phase, Phase::Moving { .. })
                    && self.game.players[self.game.turn].pos == tile
                {
                    self.pointer.drag = Some(Drag::new(tile, point));
                }
            }
            MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left) => {
                if let Some(drag) = self.pointer.drag.as_mut()
                    && let Phase::Moving { left } = self.game.phase
                {
                    drag.track(point, hits, left);
                }
                if event.kind == MouseEventKind::Up(MouseButton::Left) {
                    let held = self.pointer.held.take();
                    if let Some(drag) = self.pointer.drag.take().filter(|drag| drag.moved) {
                        if drag.valid && drag.steps != 0 {
                            self.perform(Action::Move(drag.steps));
                        } else if !drag.valid {
                            self.message = Some(
                                tr!(
                                    "Thả trên đường sáng để đi quân.",
                                    "Drop the pawn on the lit path to move."
                                )
                                .into(),
                            );
                        }
                    } else if let Some(target) = target.filter(|target| held == Some(*target)) {
                        return self.click(target);
                    }
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                if self.pointer.drag.is_none() =>
            {
                let up = event.kind == MouseEventKind::ScrollUp;
                let key = if self.modals.is_empty() {
                    // No modal open: the wheel browses squares (↑/↓ pinned).
                    if up { KeyCode::Up } else { KeyCode::Down }
                } else if up {
                    KeyCode::Up
                } else {
                    KeyCode::Down
                };
                return self.key(KeyEvent::new(key, KeyModifiers::NONE));
            }
            _ => {}
        }
        true
    }

    fn click(&mut self, target: Target) -> bool {
        self.message = None;
        if !self.modals.is_empty()
            && matches!(
                target,
                Target::Tile(_) | Target::Turn(_) | Target::Assets(_) | Target::Deed(..)
            )
        {
            return true;
        }
        match target {
            Target::Key(key) => return self.key(KeyEvent::new(key, KeyModifiers::NONE)),
            Target::Tile(id) => {
                if matches!(self.modals.last(), Some(Modal::Board(_))) {
                    self.modals.clear();
                }
                self.tile = id;
                self.pinned = true;
                if self.modals.is_empty()
                    && !self.bot_turn()
                    && matches!(self.game.phase, Phase::Moving { .. })
                    && id == (self.game.players[self.game.turn].pos + 1) % BOARD_LEN
                {
                    self.perform(Action::Step);
                }
            }
            Target::Turn(index) if !self.bot_turn() && self.rolling.is_none() => {
                self.sound(crate::audio::Cue::Click);
                if let Some(choice) = self.decision().choices.into_iter().nth(index) {
                    self.selected = index;
                    self.run_choice(choice.1);
                }
            }
            Target::Deed(tile, index) if self.rolling.is_none() => {
                if let Some(choice) = deed_actions(self, tile).into_iter().nth(index) {
                    self.tile = tile;
                    self.run_choice(choice.1);
                }
            }
            Target::Assets(owner) if self.rolling.is_none() => {
                self.modals.push(Modal::Assets { owner, selected: 0 });
            }
            Target::Row(row, key) => {
                let mut field = None;
                match self.modals.last_mut() {
                    Some(
                        Modal::Board(selected)
                        | Modal::Setup { selected, .. }
                        | Modal::Deed { selected, .. }
                        | Modal::Assets { selected, .. }
                        | Modal::Trade { selected, .. },
                    ) => *selected = row,
                    Some(Modal::Settings(selected)) => *selected = row,
                    _ => return true,
                }
                if let Some(Modal::Trade { deal, selected }) = self.modals.last() {
                    field = trade_rows(&self.game, deal)
                        .get(*selected)
                        .map(|(field, _)| *field);
                }
                let key = match (field, key) {
                    (Some(TradeField::Sender | TradeField::Receiver), _) => Some(KeyCode::Right),
                    (_, key) => key,
                };
                if let Some(key) = key {
                    return self.key(KeyEvent::new(key, KeyModifiers::NONE));
                }
            }
            Target::Amount(delta) => self.adjust_amount(delta),
            Target::Menu(index) => {
                if let Some(menu) = self.title.as_mut() {
                    if menu.selected != index {
                        menu.previous = menu.selected;
                        menu.selected = index;
                        menu.moved = std::time::Instant::now();
                    }
                    return self.choose(index);
                }
            }
            Target::Popup => {
                if !self.fx.held(&self.game) {
                    self.fx.dismiss();
                }
            }
            Target::Setup(action) => self.setup_action(action),
            _ => {}
        }
        true
    }

    fn setup_action(&mut self, action: SetupAction) {
        if !matches!(self.modals.last(), Some(Modal::Setup { .. })) {
            return;
        }
        if action == SetupAction::Start {
            self.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            return;
        }
        let mut rename = false;
        if let Some(Modal::Setup {
            settings,
            count,
            selected,
            ..
        }) = self.modals.last_mut()
        {
            match action {
                SetupAction::Count(delta) => {
                    *count = count.saturating_add_signed(delta).clamp(2, TOKENS.len());
                    *selected = (*selected).min(*count);
                }
                SetupAction::Toggle if *selected > 0 && *selected <= *count => {
                    settings[*selected - 1].bot = !settings[*selected - 1].bot;
                }
                SetupAction::Name if *selected > 0 && *selected <= *count => rename = true,
                _ => {}
            }
        }
        if rename {
            let seat = match self.modals.last() {
                Some(Modal::Setup { selected, .. }) => selected.saturating_sub(1),
                _ => 0,
            };
            let input = match self.modals.last() {
                Some(Modal::Setup { settings, .. }) => settings[seat].name.clone(),
                _ => String::new(),
            };
            self.modals.push(Modal::Input {
                field: InputField::Name(seat),
                input,
            });
        }
    }

    fn adjust_amount(&mut self, delta: Money) {
        let range = match (self.modals.last(), &self.game.phase) {
            (Some(Modal::Bid { .. }), Phase::Auction(auction)) => {
                auction.minimum()..=self.game.players[self.game.actor()].cash
            }
            (
                Some(Modal::Input {
                    field: InputField::Cash(side),
                    ..
                }),
                _,
            ) => {
                let Some(Modal::Trade { deal, .. }) = self.modals.iter().rev().nth(1) else {
                    return;
                };
                let seat = match side {
                    Side::Left => deal.a,
                    Side::Right => deal.b,
                };
                0..=self.game.players[seat].cash
            }
            _ => return,
        };
        if let Some(Modal::Bid { input, .. } | Modal::Input { input, .. }) = self.modals.last_mut()
        {
            let value = input
                .parse::<Money>()
                .unwrap_or(*range.start())
                .saturating_add(delta);
            *input = value.clamp(*range.start(), *range.end()).to_string();
        }
    }
}
