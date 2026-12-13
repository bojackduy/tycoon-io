use super::*;

fn fresh(count: usize) -> Game {
    let mut game = Game::with_rules(
        default_settings().into_iter().take(count).collect(),
        Rules::classic(),
    );
    game.phase = Phase::Roll;
    game
}

fn act(game: &mut Game, action: Action) {
    game.dispatch(action.clone(), || {
        panic!("{action:?} unexpectedly rolled dice")
    })
    .unwrap();
}

fn roll(game: &mut Game, a: u8, b: u8) {
    game.dispatch(Action::Roll, || [a, b]).unwrap();
    if matches!(game.phase, Phase::Moving { .. }) {
        act(game, Action::Walk);
    }
}

fn own(game: &mut Game, player: Seat, spaces: impl IntoIterator<Item = Space>) {
    for id in spaces {
        game.titles[id].owner = Some(player);
    }
}

fn draw_next(game: &mut Game, id: CardId) {
    let deck = &mut game.decks[Card::deck(id).index()];
    deck.retain(|&other| other != id);
    deck.push_front(id);
}

fn manage(game: &mut Game, player: Seat, tile: Space, action: AssetAction) {
    act(
        game,
        Action::Manage {
            player,
            tile,
            action,
        },
    );
}

fn bid(game: &mut Game, amount: Money, target: Space) {
    act(game, Action::Bid { amount, target });
}

#[test]
fn forty_spaces_full_decks_and_tied_opening_rolls() {
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    assert_eq!(BOARD.len(), 40);
    assert_eq!(BOARD.iter().filter(|tile| tile.price > 0).count(), 28);
    assert_eq!(game.decks.each_ref().map(VecDeque::len), [16, 16]);
    let mut rolls = [[4, 5], [3, 4], [3, 6], [1, 1], [3, 3]].into_iter();
    game.dispatch(Action::Start, || rolls.next().unwrap())
        .unwrap();
    assert!(rolls.next().is_none());
    assert_eq!(game.turn, 2);
    assert_eq!(game.phase, Phase::Roll);
    assert!(game.players.iter().all(|p| p.cash == 1500) && game.is_valid());
}

#[test]
fn movement_pays_go_once_and_only_resolves_the_destination() {
    let mut game = fresh(3);
    game.players[0].pos = 39;
    draw_next(&mut game, 17);
    game.dispatch(Action::Roll, || [2, 3]).unwrap();
    assert_eq!(game.phase, Phase::Moving { left: 5 });
    assert_eq!((game.players[0].pos, game.players[0].cash), (39, 1500));
    assert!(game.dispatch(Action::Buy, || unreachable!()).is_err());
    act(&mut game, Action::Step);
    assert_eq!(game.phase, Phase::Moving { left: 4 });
    assert_eq!((game.players[0].pos, game.players[0].cash), (0, 1700));
    act(&mut game, Action::Step);
    assert_eq!(game.phase, Phase::Moving { left: 3 });
    assert!(game.is_valid());
    act(&mut game, Action::Walk);
    assert_eq!(game.phase, Phase::End);
    assert_eq!((game.players[0].pos, game.players[0].cash), (4, 1500));
    assert_eq!(game.decks[1].front(), Some(&17));
    assert_eq!(game.titles[1].owner, None);
    assert_eq!(
        game.history
            .iter()
            .filter(|entry| entry.detail.vi == "Đi qua Xuất phát" && entry.detail.en == "Passed GO")
            .count(),
        1
    );
}

#[test]
fn third_double_sends_player_to_jail_without_moving() {
    let mut game = fresh(3);
    game.players[0].pos = 38;
    draw_next(&mut game, 17);
    roll(&mut game, 1, 1);
    assert_eq!((game.players[0].pos, game.players[0].cash), (0, 1700));
    roll(&mut game, 1, 1);
    assert_eq!(game.phase, Phase::Card(17));
    act(&mut game, Action::ReadCard);
    assert_eq!(game.phase, Phase::Roll);
    roll(&mut game, 6, 6);
    assert_eq!(game.phase, Phase::End);
    assert_eq!(
        (
            game.players[0].pos,
            game.players[0].cash,
            game.players[0].jail
        ),
        (10, 1900, Some(0))
    );
}

#[test]
fn jail_doubles_move_once_and_third_failed_roll_is_reused_after_bail() {
    let mut game = fresh(3);
    game.phase = Phase::Jail;
    game.players[0].pos = 10;
    game.players[0].jail = Some(0);
    own(&mut game, 0, [14, 15]);
    roll(&mut game, 2, 2);
    assert_eq!(
        (game.players[0].pos, game.players[0].jail, &game.phase),
        (14, None, &Phase::End)
    );
    game.phase = Phase::Jail;
    game.players[0].pos = 10;
    game.players[0].jail = Some(2);
    game.players[0].cash = 20;
    roll(&mut game, 2, 3);
    assert!(matches!(game.phase, Phase::Debt(_)));
    assert_eq!(game.players[0].pos, 10);
    assert!(game.is_valid());
    manage(&mut game, 0, 14, AssetAction::Mortgage);
    act(&mut game, Action::PayDebt);
    assert_eq!(game.phase, Phase::Moving { left: 5 });
    act(&mut game, Action::Walk);
    assert_eq!(
        (
            game.players[0].pos,
            game.players[0].cash,
            game.players[0].jail
        ),
        (15, 50, None)
    );
    assert_eq!(game.phase, Phase::End);
}

#[test]
fn jail_card_returns_to_the_deck_when_used() {
    let mut game = fresh(3);
    game.phase = Phase::Jail;
    game.players[0].pos = 10;
    game.players[0].jail = Some(1);
    game.decks[0].retain(|&id| id != 9);
    game.players[0].cards.push(9);
    assert!(game.is_valid());
    act(&mut game, Action::UseJailCard);
    assert_eq!(game.phase, Phase::Roll);
    assert_eq!(game.players[0].jail, None);
    assert_eq!(game.decks[0].back(), Some(&9));
}

#[test]
fn utility_uses_a_fresh_roll_and_nearest_railroad_charges_double() {
    let mut game = fresh(3);
    own(&mut game, 1, [5, 12, 15]);
    game.players[0].pos = 33;
    draw_next(&mut game, 6);
    roll(&mut game, 1, 2);
    act(&mut game, Action::ReadCard);
    assert_eq!(
        game.phase,
        Phase::Utility {
            tile: 12,
            special: true
        }
    );
    game.dispatch(Action::Utility, || [4, 4]).unwrap();
    assert_eq!((game.players[0].cash, game.players[1].cash), (1620, 1580));
    assert_eq!(game.phase, Phase::End);

    game.phase = Phase::Roll;
    game.players[0].pos = 9;
    roll(&mut game, 1, 2);
    game.dispatch(Action::Utility, || [5, 1]).unwrap();
    assert_eq!(game.players[0].cash, 1596);
    game.phase = Phase::Roll;
    game.players[0].pos = 4;
    draw_next(&mut game, 4);
    roll(&mut game, 1, 2);
    act(&mut game, Action::ReadCard);
    assert_eq!((game.players[0].pos, game.players[0].cash), (15, 1496));
}

#[test]
fn chance_can_chain_into_community_chest_without_duplicating_cards() {
    let mut game = fresh(3);
    game.players[0].pos = 33;
    draw_next(&mut game, 10);
    draw_next(&mut game, 18);
    roll(&mut game, 1, 2);
    act(&mut game, Action::ReadCard);
    assert_eq!(game.phase, Phase::Card(18));
    assert!(game.is_valid());
    act(&mut game, Action::ReadCard);
    assert_eq!((game.players[0].pos, game.players[0].cash), (33, 1450));
    assert_eq!(
        (game.decks[0].back(), game.decks[1].back()),
        (Some(&10), Some(&18))
    );
    assert!(game.is_valid());
}

#[test]
fn passing_does_not_bar_new_offers_and_no_bids_keep_the_deed_with_the_bank() {
    let mut game = fresh(3);
    roll(&mut game, 1, 2);
    act(&mut game, Action::Auction);
    assert_eq!(game.actor(), 0);
    assert!(
        game.dispatch(
            Action::Bid {
                amount: 9,
                target: 3
            },
            || unreachable!()
        )
        .is_err()
    );
    act(&mut game, Action::Pass);
    bid(&mut game, 20, 3);
    act(&mut game, Action::Pass);
    assert_eq!(game.actor(), 0);
    bid(&mut game, 21, 3);
    act(&mut game, Action::Pass);
    act(&mut game, Action::Pass);
    assert_eq!(
        (game.titles[3].owner, game.players[0].cash),
        (Some(0), 1479)
    );
    assert_eq!(game.phase, Phase::End);

    game.phase = Phase::Roll;
    game.players[0].pos = 0;
    roll(&mut game, 2, 3);
    act(&mut game, Action::Auction);
    for _ in 0..3 {
        act(&mut game, Action::Pass);
    }
    assert_eq!((game.titles[5].owner, game.players[0].cash), (None, 1479));
    assert_eq!(game.phase, Phase::End);
}

#[test]
fn even_building_mortgages_and_hotel_inventory() {
    let mut game = fresh(3);
    own(&mut game, 0, [1, 3, 5, 15]);
    manage(&mut game, 0, 1, AssetAction::Mortgage);
    assert_eq!(game.rent(1, 0, false), 0);
    assert_eq!(game.rent(3, 0, false), 8);
    assert!(game.assets(3, 0).build.is_none());
    manage(&mut game, 0, 15, AssetAction::Mortgage);
    assert_eq!(game.rent(5, 0, false), 50);
    manage(&mut game, 0, 1, AssetAction::Redeem);
    manage(&mut game, 0, 1, AssetAction::Build);
    assert!(game.assets(1, 0).build.is_none());
    for id in [3, 1, 3, 1, 3, 1, 3, 1] {
        manage(&mut game, 0, id, AssetAction::Build);
    }
    assert_eq!((game.titles[1].level(), game.titles[3].level()), (5, 4));
    assert_eq!(game.inventory(), (28, 11));
    assert_eq!(game.rent(1, 0, false), 250);
    assert!(game.assets(3, 0).sell.is_none());
    manage(&mut game, 0, 1, AssetAction::Sell);
    assert_eq!(game.inventory(), (24, 12));
    assert!(game.is_valid());
}

#[test]
fn selling_a_whole_improved_property_returns_bare_land_to_the_bank() {
    let mut game = fresh(3);
    own(&mut game, 0, [1, 3]);
    assert_eq!(game.assets(1, 0).sell_outright, None);
    manage(&mut game, 0, 1, AssetAction::Build);
    // Mortgage value $30 plus half the $50 house.
    assert_eq!(game.assets(1, 0).sell_outright, Some(55));
    let cash = game.players[0].cash;
    manage(&mut game, 0, 1, AssetAction::SellOutright);
    assert_eq!(game.players[0].cash, cash + 55);
    let title = &game.titles[1];
    assert!(title.owner.is_none() && !title.mortgaged && title.level() == 0);
    assert_eq!(game.inventory(), (32, 12), "buildings come back");
    assert!(game.is_valid(), "the bare land can be bought again");
}

#[test]
fn the_last_house_is_auctioned_and_the_original_decision_restored() {
    let mut game = fresh(3);
    own(&mut game, 0, Group::Brown.spaces());
    own(&mut game, 1, Group::Sky.spaces());
    for group in [Group::Pink, Group::Orange, Group::Red] {
        own(&mut game, 2, group.spaces());
    }
    for id in [11, 13, 14, 16, 18, 19, 21, 23, 24] {
        game.titles[id].costs = vec![
            100;
            if id >= 21 {
                if id == 24 { 3 } else { 2 }
            } else {
                4
            }
        ];
    }
    assert_eq!(game.inventory().0, 1);
    manage(&mut game, 0, 1, AssetAction::Build);
    assert_eq!(game.actor(), 1);
    assert!(game.is_valid());
    bid(&mut game, 55, 6);
    act(&mut game, Action::Pass);
    act(&mut game, Action::Pass);
    assert_eq!(game.phase, Phase::Roll);
    assert_eq!(
        (
            game.players[1].cash,
            game.inventory().0,
            game.titles[6].level()
        ),
        (1445, 0, 1)
    );
}

#[test]
fn a_hotel_can_be_liquidated_with_its_set_when_the_bank_lacks_houses() {
    let mut game = fresh(3);
    own(&mut game, 0, Group::Brown.spaces());
    game.titles[1].costs = vec![50; 5];
    game.titles[3].costs = vec![50; 4];
    for group in [Group::Pink, Group::Orange, Group::Red] {
        own(&mut game, 1, group.spaces());
        for id in group.spaces() {
            game.titles[id].costs = vec![100; 3];
        }
    }
    assert_eq!(game.inventory(), (1, 11));
    assert!(game.assets(1, 0).sell.is_none());
    manage(&mut game, 0, 1, AssetAction::Clear);
    assert_eq!(game.players[0].cash, 1725);
    assert_eq!(game.inventory(), (5, 12));
}

#[test]
fn trade_rejects_improved_titles_and_charges_transfer_interest() {
    let mut game = fresh(3);
    own(&mut game, 0, [1, 3]);
    own(&mut game, 1, [12]);
    game.titles[1].costs.push(50);
    let mut deal = Deal::new(0, 1);
    deal.left.cash = 90;
    deal.left.titles.push(3);
    deal.right.titles.push(12);
    assert!(game.trade_error(&deal).is_err());
    manage(&mut game, 0, 1, AssetAction::Sell);
    manage(&mut game, 1, 12, AssetAction::Mortgage);
    act(&mut game, Action::Offer(deal));
    assert_eq!(game.actor(), 1);
    assert!(game.is_valid());
    act(&mut game, Action::Reply(true));
    assert_eq!(
        game.phase,
        Phase::Transfer {
            player: 0,
            tile: 12
        }
    );
    assert!(game.is_valid());
    assert_eq!(
        (game.titles[3].owner, game.titles[12].owner),
        (Some(1), Some(0))
    );
    act(&mut game, Action::Transfer { redeem: false });
    assert_eq!(
        (game.players[0].cash, game.titles[12].mortgaged),
        (1427, true)
    );
    manage(&mut game, 0, 12, AssetAction::Redeem);
    assert_eq!(
        (game.players[0].cash, game.titles[12].mortgaged),
        (1344, false)
    );
}

#[test]
fn bankruptcy_transfers_cards_deeds_and_sale_proceeds_to_a_player() {
    let mut game = fresh(3);
    own(&mut game, 0, [1, 3, 12]);
    own(&mut game, 1, [37, 39]);
    game.titles[1].costs.push(50);
    game.titles[12].mortgaged = true;
    game.titles[37].costs.push(200);
    game.titles[39].costs.push(200);
    game.decks[1].retain(|&id| id != 20);
    game.players[0].cards.push(20);
    game.players[0].pos = 34;
    game.players[0].cash = 20;
    roll(&mut game, 2, 3);
    act(&mut game, Action::Bankrupt);
    assert!(game.players[0].out);
    assert_eq!(game.asset_ids(1).collect::<Vec<_>>(), [1, 3, 12, 37, 39]);
    assert_eq!(game.players[1].cards, [20]);
    assert_eq!((game.titles[1].level(), game.players[1].cash), (0, 1545));
    assert_eq!(
        game.phase,
        Phase::Transfer {
            player: 1,
            tile: 12
        }
    );
    act(&mut game, Action::Transfer { redeem: true });
    assert_eq!((game.players[1].cash, game.turn), (1462, 1));
}

#[test]
fn bankruptcy_to_the_bank_clears_mortgages_and_reauctions_each_deed() {
    let mut game = fresh(3);
    own(&mut game, 0, [1, 3]);
    game.titles[1].mortgaged = true;
    game.players[0].cash = 0;
    roll(&mut game, 1, 3);
    act(&mut game, Action::Bankrupt);
    assert!(matches!(&game.phase, Phase::Auction(auction) if auction.lot == Lot::Title(1)));
    assert!(!game.titles[1].mortgaged);
    assert!(game.is_valid());
    bid(&mut game, 10, 1);
    act(&mut game, Action::Pass);
    assert!(matches!(&game.phase, Phase::Auction(auction) if auction.lot == Lot::Title(3)));
    act(&mut game, Action::Pass);
    act(&mut game, Action::Pass);
    assert_eq!(
        (game.titles[1].owner, game.titles[3].owner),
        (Some(1), None)
    );
    assert_eq!((game.turn, game.phase), (1, Phase::Roll));
}

#[test]
fn birthday_collection_continues_after_an_opponent_goes_bankrupt() {
    let mut game = fresh(3);
    game.players[0].pos = 39;
    game.players[1].cash = 5;
    draw_next(&mut game, 24);
    roll(&mut game, 1, 2);
    act(&mut game, Action::ReadCard);
    assert_eq!(game.actor(), 1);
    act(&mut game, Action::Bankrupt);
    assert_eq!(game.phase, Phase::End);
    assert_eq!(
        game.players.iter().map(|p| p.cash).collect::<Vec<_>>(),
        [1715, 0, 1490]
    );
}

#[test]
fn bots_trade_a_stalled_color_set_and_play_through_to_a_winner() {
    let mut game = fresh(5);
    game.phase = Phase::End;
    own(&mut game, 0, [1]);
    own(&mut game, 1, [3]);
    let offer = game.bot_action().unwrap();
    assert!(matches!(&offer, Action::Offer(deal) if deal.right.titles == [3]));
    act(&mut game, offer);
    let reply = game.bot_action().unwrap();
    act(&mut game, reply);
    assert!(game.owns_group(Group::Brown, 0));
    game.decks = [(0..16).collect(), (16..32).collect()];
    let mut seed = 8u32;
    let mut dice = || {
        std::array::from_fn(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((u64::from(seed) * 6) >> 32) as u8 + 1
        })
    };
    for _ in 0..5000 {
        if matches!(game.phase, Phase::Won(_)) {
            break;
        }
        let action = game.bot_action().unwrap();
        game.dispatch(action.clone(), &mut dice)
            .unwrap_or_else(|err| panic!("Turn {} {action:?}: {err}", game.turn_no));
        assert!(
            game.is_valid(),
            "Turn {} after {action:?}: {:?}",
            game.turn_no,
            game.phase
        );
    }
    assert!(matches!(game.phase, Phase::Won(_)));
    assert_eq!(game.eliminated.len(), 4);
    assert_eq!(game.active().count(), 1);
    assert!(game.dispatch(Action::Roll, || unreachable!()).is_err());
}

#[test]
fn every_journal_line_is_kept_in_both_languages() {
    let mut game = fresh(3);
    let name = game.players[0].name().to_owned();
    game.players[0].pos = 38;
    game.dispatch(Action::Roll, || [2, 3]).unwrap();
    act(&mut game, Action::Walk);
    let paid = game
        .history
        .iter()
        .find(|entry| entry.detail.en == "Passed GO")
        .unwrap();
    assert_eq!(paid.text.en, format!("{name} receives $200."));
    assert_eq!(paid.text.vi, format!("{name} nhận $200."));
    let rolled = game
        .history
        .iter()
        .find(|entry| entry.text.en.contains(" rolls "))
        .unwrap();
    assert_eq!(rolled.text.vi, format!("{name} tung 2 + 3."));
}

fn table(count: usize, rules: Rules) -> Game {
    let mut game = Game::with_rules(default_settings().into_iter().take(count).collect(), rules);
    game.phase = Phase::Roll;
    game
}

#[test]
fn landing_on_your_own_street_offers_one_upgrade_without_the_full_set() {
    let mut game = table(2, Rules::default());
    own(&mut game, 0, [6]);
    game.players[0].pos = 1;
    roll(&mut game, 2, 3);
    assert_eq!(game.phase, Phase::Upgrade(6));
    // Only one deed of the light-blue set: classic building stays closed.
    assert!(game.assets(6, 0).build.is_none());
    // Mortgaging another deed to raise cash is allowed mid-decision.
    own(&mut game, 0, [15]);
    manage(&mut game, 0, 15, AssetAction::Mortgage);
    assert!(game.titles[15].mortgaged);
    act(&mut game, Action::Upgrade(true));
    assert_eq!(game.titles[6].level(), 1);
    assert_eq!(game.players[0].cash, START_CASH + 100 - 50);
    assert!(game.is_valid());
    assert_eq!(game.phase, Phase::End);
    // Houses on sibling streets no longer block mortgaging a bare one.
    own(&mut game, 0, [8]);
    assert_eq!(game.assets(8, 0).mortgage, Some(50));
    manage(&mut game, 0, 8, AssetAction::Mortgage);
    assert!(game.titles[8].mortgaged && game.is_valid());
}

#[test]
fn declining_the_upgrade_and_classic_rules_never_offer_it() {
    let mut game = table(2, Rules::default());
    own(&mut game, 0, [6]);
    game.players[0].pos = 1;
    roll(&mut game, 2, 3);
    act(&mut game, Action::Upgrade(false));
    assert_eq!(game.titles[6].level(), 0);
    assert_eq!(game.phase, Phase::End);

    let mut game = table(2, Rules::classic());
    own(&mut game, 0, [6]);
    game.players[0].pos = 1;
    roll(&mut game, 2, 3);
    assert_eq!(game.phase, Phase::End);
}

#[test]
fn the_upgrade_needs_cash_and_stops_at_a_hotel() {
    let mut game = table(2, Rules::default());
    own(&mut game, 0, [6]);
    game.players[0].cash = 10;
    game.players[0].pos = 1;
    roll(&mut game, 2, 3);
    assert!(game.dispatch(Action::Upgrade(true), || [1, 1]).is_err());
    act(&mut game, Action::Upgrade(false));

    let mut game = table(2, Rules::default());
    own(&mut game, 0, [6]);
    game.titles[6].costs = vec![50; 5];
    game.players[0].pos = 1;
    roll(&mut game, 2, 3);
    assert_eq!(game.phase, Phase::End);
}

#[test]
fn free_parking_jackpot_collects_fees_and_pays_the_lander() {
    let rules = Rules {
        jackpot: true,
        ..Rules::default()
    };
    let mut game = table(2, rules);
    game.players[0].pos = 1;
    roll(&mut game, 1, 2); // Income Tax $200
    assert_eq!(game.pot, 200);
    act(&mut game, Action::End);
    game.players[1].pos = 15;
    roll(&mut game, 2, 3); // Free Parking
    assert_eq!(game.pot, 0);
    assert_eq!(game.players[1].cash, START_CASH + 200);
    assert!(game.is_valid());

    // Without the rule, taxes just leave the table.
    let mut game = table(2, Rules::default());
    game.players[0].pos = 1;
    roll(&mut game, 1, 2);
    assert_eq!(game.pot, 0);
}

#[test]
fn double_go_and_starting_cash_rules() {
    let rules = Rules {
        double_go: true,
        start_cash: 2000,
        ..Rules::default()
    };
    let mut game = table(2, rules);
    assert_eq!(game.players[0].cash, 2000);
    game.players[0].pos = 35;
    roll(&mut game, 2, 3);
    assert_eq!(game.players[0].cash, 2000 + 400);
    game.players[0].pos = 35;
    game.phase = Phase::Roll;
    roll(&mut game, 3, 4);
    assert_eq!(game.players[0].cash, 2000 + 400 + 200);
}

#[test]
fn old_saves_without_rules_load_as_classic() {
    let game = fresh(2);
    let mut json: serde_json::Value = serde_json::to_value(&game).unwrap();
    json.as_object_mut().unwrap().remove("rules");
    json.as_object_mut().unwrap().remove("pot");
    let loaded: Game = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.rules, Rules::classic());
    assert!(loaded.is_valid());
}

#[test]
fn actions_report_events_for_the_interface() {
    let mut game = table(2, Rules::default());
    game.players[0].pos = 38;
    roll(&mut game, 2, 2); // doubles, pass GO, land on 2 (Community Chest)
    assert!(game.events.contains(&Event::Doubles(0)));
    assert!(game.events.iter().any(|event| matches!(
        event,
        Event::Cash {
            to: Some(0),
            amount: 200,
            kind: Cash::Salary,
            ..
        }
    )));
    assert!(
        game.events
            .iter()
            .any(|event| matches!(event, Event::Card { player: 0, .. }))
    );
}

#[test]
fn an_unowned_square_can_be_skipped_without_an_auction() {
    let mut game = table(2, Rules::default());
    game.players[0].pos = 1;
    roll(&mut game, 1, 1); // Baltic Avenue, doubles
    assert_eq!(game.phase, Phase::Purchase(3));
    act(&mut game, Action::Skip);
    assert_eq!(game.titles[3].owner, None);
    assert_eq!(game.players[0].cash, START_CASH);
    assert_eq!(game.phase, Phase::Roll, "doubles still roll again");
    assert!(game.is_valid());

    // Classic tables make you buy or auction.
    let mut game = table(2, Rules::classic());
    game.players[0].pos = 1;
    roll(&mut game, 1, 1);
    assert!(game.dispatch(Action::Skip, || [1, 1]).is_err());

    // A game saved before the rule existed gets it.
    let game = table(2, Rules::default());
    let mut json = serde_json::to_value(&game).unwrap();
    json["rules"].as_object_mut().unwrap().remove("skip");
    let loaded: Game = serde_json::from_value(json).unwrap();
    assert!(loaded.rules.skip);
}

#[test]
fn bots_skip_what_they_will_not_buy() {
    let mut game = table(2, Rules::default());
    game.players[0].settings.bot = true;
    game.players[0].cash = 50;
    game.players[0].pos = 36;
    roll(&mut game, 1, 2); // Boardwalk at $400
    assert_eq!(game.phase, Phase::Purchase(39));
    assert_eq!(game.bot_action(), Some(Action::Skip));
}

#[test]
fn passing_in_an_auction_leaves_it_for_good() {
    let mut game = table(3, Rules::default());
    roll(&mut game, 1, 2); // Baltic Avenue
    act(&mut game, Action::Auction);
    assert_eq!(game.actor(), 0);
    act(&mut game, Action::Pass);
    assert_eq!(game.actor(), 1);
    bid(&mut game, 20, 3);
    assert_eq!(game.actor(), 2);
    bid(&mut game, 25, 3);
    // Player 0 passed: after new bids only player 1 is asked again.
    assert_eq!(game.actor(), 1);
    act(&mut game, Action::Pass);
    assert_eq!(game.titles[3].owner, Some(2));
    assert_eq!(game.players[2].cash, START_CASH - 25);
    assert!(game.is_valid());
}

#[test]
fn bots_settle_an_auction_in_a_few_bids() {
    let mut game = table(3, Rules::default());
    for player in &mut game.players {
        player.settings.bot = true;
    }
    game.players[0].pos = 36;
    roll(&mut game, 1, 2); // Boardwalk
    act(&mut game, Action::Auction);
    let mut moves = 0;
    while matches!(game.phase, Phase::Auction(_)) {
        let action = game.bot_action().unwrap();
        game.dispatch(action, || unreachable!()).unwrap();
        moves += 1;
        assert!(moves < 20, "an auction among bots should end quickly");
    }
    assert!(game.titles[39].owner.is_some());
}

#[test]
fn an_opponents_house_does_not_block_my_mortgage_trade_or_sale() {
    // Default (land-upgrade) rules: each player builds on their own street,
    // so the opponent's house on Baltic must not freeze my Mediterranean.
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    game.phase = Phase::Roll;
    own(&mut game, 0, [1]);
    own(&mut game, 1, [3]);
    game.titles[3].costs.push(50);
    assert_eq!(game.assets(1, 0).mortgage, Some(30));
    assert!(game.tradeable(0).any(|id| id == 1));
    manage(&mut game, 0, 1, AssetAction::Mortgage);
    assert!(game.titles[1].mortgaged);
    assert!(game.is_valid());
    // Nor does their taller stack block selling my own smaller house.
    own(&mut game, 0, [6]);
    game.titles[6].costs.push(50);
    own(&mut game, 1, [8, 9]);
    game.titles[8].costs = vec![50, 50];
    game.titles[9].costs = vec![50, 50];
    assert!(game.assets(6, 0).sell.is_some());
    manage(&mut game, 0, 6, AssetAction::Sell);
    assert_eq!(game.titles[6].level(), 0);
    assert!(game.is_valid());
}

#[test]
fn clearing_a_hotel_sells_only_my_own_buildings() {
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    game.phase = Phase::Roll;
    own(&mut game, 0, [1, 6]);
    own(&mut game, 1, [3]);
    game.titles[1].costs = vec![50; 5];
    game.titles[3].costs = vec![50];
    game.titles[6].costs = vec![50];
    for group in [Group::Pink, Group::Orange, Group::Red] {
        own(&mut game, 1, group.spaces());
        for id in group.spaces() {
            game.titles[id].costs = vec![100; 3];
        }
    }
    assert_eq!(game.inventory().0, 3);
    assert_eq!(game.assets(1, 0).clear, Some(125));
    manage(&mut game, 0, 1, AssetAction::Clear);
    assert_eq!(game.players[0].cash, START_CASH + 125);
    assert_eq!(game.titles[3].costs, vec![50]);
    assert!(game.is_valid());
}

#[test]
fn the_turn_player_can_manage_while_moving_and_reading_a_card() {
    let mut game = Game::new(default_settings().into_iter().take(2).collect());
    own(&mut game, 0, [1, 5]);
    game.dice = Some([2, 2]);
    game.phase = Phase::Moving { left: 4 };
    game.queue.push_back(Task::Restore(Phase::End));
    assert!(game.assets(1, 0).mortgage.is_some());
    assert!(game.can_offer(0));
    manage(&mut game, 0, 1, AssetAction::Mortgage);
    assert!(game.is_valid());
    game.players[0].pos = 7;
    game.decks[0].retain(|&id| id != 0);
    game.phase = Phase::Card(0);
    assert!(game.assets(5, 0).mortgage.is_some());
    manage(&mut game, 0, 5, AssetAction::Mortgage);
    assert!(game.is_valid());
}

#[test]
fn auction_bidders_can_raise_cash_but_not_touch_the_lot() {
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    own(&mut game, 0, [1, 5]);
    own(&mut game, 2, [11]);
    game.players[0].pos = 9;
    game.phase = Phase::Auction(Auction {
        lot: Lot::Title(9),
        leader: None,
        waiting: [0, 1].into(),
        out: vec![],
    });
    game.queue.push_back(Task::Restore(Phase::Purchase(9)));
    assert!(game.assets(1, 0).mortgage.is_some());
    assert!(!game.can_offer(0));
    manage(&mut game, 0, 1, AssetAction::Mortgage);
    assert!(game.is_valid());
    // A player who is not in the auction manages nothing.
    assert!(!game.can_manage(2));
    assert_eq!(game.assets(11, 2).mortgage, None);
}

#[test]
fn building_auction_locks_the_bidders_own_group_tiles() {
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    game.phase = Phase::Roll;
    own(&mut game, 0, [1, 3, 5]);
    game.titles[1].costs = vec![50, 50];
    game.titles[3].costs = vec![50, 50];
    game.phase = Phase::Auction(Auction {
        lot: Lot::Building {
            kind: Building::House,
            requester: 0,
            tile: 1,
            choices: vec![
                Bidder {
                    player: 0,
                    tiles: vec![1, 3],
                },
                Bidder {
                    player: 1,
                    tiles: vec![6],
                },
            ],
        },
        leader: None,
        waiting: [0, 1].into(),
        out: vec![],
    });
    // Selling from the lot's own group would invalidate the auction.
    assert_eq!(game.assets(1, 0).sell, None);
    assert_eq!(game.assets(1, 0).mortgage, None);
    // Other property is fair game for raising a bid.
    assert!(game.assets(5, 0).mortgage.is_some());
}

#[test]
fn trade_parties_can_raise_cash_but_not_on_the_deal_tiles() {
    let mut game = Game::new(default_settings().into_iter().take(3).collect());
    own(&mut game, 0, [1, 5, 9]);
    own(&mut game, 1, [12]);
    game.titles[9].mortgaged = true;
    let mut deal = Deal::new(0, 1);
    deal.left.cash = 10;
    deal.left.titles = vec![1];
    game.phase = Phase::Trade(deal);
    game.queue.push_back(Task::Restore(Phase::End));
    assert_eq!(game.assets(1, 0).mortgage, None);
    assert!(game.assets(5, 0).mortgage.is_some());
    // Redeeming spends cash the pending deal may rely on.
    assert_eq!(game.assets(9, 0).redeem, None);
    assert!(!game.can_offer(0));
    assert!(!game.can_manage(2));
    manage(&mut game, 0, 5, AssetAction::Mortgage);
    assert!(game.is_valid());
}
