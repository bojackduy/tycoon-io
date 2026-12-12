//! Browser entry point. Only the game and room codec cross into WebAssembly.
#[macro_use]
#[allow(dead_code)]
mod lang;
#[allow(dead_code)]
mod data;
#[path = "app/decision.rs"]
mod decision;
#[allow(dead_code)]
mod game;
#[allow(dead_code)]
#[path = "net/wire.rs"]
mod wire;

use data::{BOARD, Kind, TOKENS};
use game::{Action, Game, Phase, Rules, Settings};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn catalogue(english: bool) -> String {
    lang::set_en(english);
    let tiles: Vec<_> = BOARD
        .iter()
        .map(|tile| {
            let (kind, rents) = match tile.kind {
                Kind::Street(_, rents) => ("street", json!(rents)),
                Kind::Rail => ("rail", json!([25, 50, 100, 200])),
                Kind::Utility => ("utility", json!([4, 10])),
                Kind::Tax(tax) => ("tax", json!([tax])),
                _ => ("other", json!([])),
            };
            json!({
                "name": tile.name(), "short": tile.short(), "label": tile.label(),
                "kind": kind, "rents": rents, "price": tile.price,
                "mortgage": tile.mortgage(), "interest": tile.interest(),
                "cost": tile.group().map(|g| g.cost()),
                "color": tile.group().map(|g| format!("#{:06x}",g.info().1)),
            })
        })
        .collect();
    let tokens: Vec<_> = TOKENS
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"name": data::token_name(i), "color": format!("#{:06x}", t.2)}))
        .collect();
    json!({"players":game::default_settings(), "tiles":tiles, "tokens":tokens,
           "rules":Rules::default(), "classic":Rules::classic(), "version":wire::PROTOCOL})
    .to_string()
}

fn parse<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

#[wasm_bindgen]
pub struct Table(Game);

#[wasm_bindgen]
impl Table {
    pub fn create(settings: &str, rules: &str) -> Result<Table, String> {
        let players: Vec<Settings> = parse(settings)?;
        if !(2..=TOKENS.len()).contains(&players.len()) || players[0].bot {
            return Err(tr!("Cần người ở ghế đầu.", "Seat one must be human.").into());
        }
        Self::checked(Game::with_rules(players, parse(rules)?))
    }

    pub fn restore(save: &str) -> Result<Table, String> {
        Self::checked(parse(save)?)
    }

    fn checked(game: Game) -> Result<Table, String> {
        if !game.is_valid() {
            return Err(tr!("Ván không hợp lệ.", "Invalid game state.").into());
        }
        Ok(Table(game))
    }

    pub fn act(&mut self, input: &str) -> Result<String, String> {
        let game = &mut self.0;
        let action: Action = if input == "bot" && game.players[game.actor()].settings.bot {
            game.bot_action().ok_or("No bot move")?
        } else {
            parse(input)?
        };
        game.dispatch(action.clone(), || {
            std::array::from_fn(|_| rand::random_range(1..=6))
        })?;
        game.events.clear();
        serde_json::to_string(&action).map_err(|e| e.to_string())
    }

    pub fn view(&self) -> String {
        make_view(&self.0)
    }
}

fn make_view(g: &Game) -> String {
    let actor = g.actor();
    let decision = g.decision();
    let hints: Vec<_> = decision
        .choices
        .iter()
        .map(|(_, c)| g.consequence(c))
        .collect();
    let deeds: Vec<_> = g.titles.iter().enumerate().map(|(i, title)| {
            json!({"rent":g.rent(i, 1, false), "actions":title.owner.map(|p| g.assets(i,p))})
        }).collect();
    let players: Vec<_> = (0..g.players.len())
        .map(|p| json!({"offer":g.can_offer(p), "titles":g.tradeable(p).collect::<Vec<_>>()}))
        .collect();
    let bid = match &g.phase {
        Phase::Auction(a) => Some(json!({"minimum":a.minimum(), "targets":a.targets(actor)})),
        _ => None,
    };
    json!({"game":g, "actor":actor, "decision":decision, "hints":hints, "deeds":deeds,
               "players":players, "bid":bid, "inventory":g.inventory()})
    .to_string()
}

#[wasm_bindgen]
pub fn view_of(game: &str) -> Result<String, String> {
    let g: Game = parse(game)?;
    Ok(make_view(&g))
}

#[wasm_bindgen]
pub fn encode(message: &str) -> Result<Vec<u8>, String> {
    Ok(wire::encode(&parse::<wire::ClientMsg>(message)?))
}

#[wasm_bindgen]
pub fn decode(frame: &[u8]) -> Result<String, String> {
    let msg = wire::decode::<wire::ServerMsg>(frame)
        .ok_or(tr!("Phòng không tương thích.", "Incompatible room."))?;
    serde_json::to_string(&msg).map_err(|e| e.to_string())
}
