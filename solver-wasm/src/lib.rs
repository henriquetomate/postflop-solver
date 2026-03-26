#![allow(clippy::too_many_arguments)]

extern crate wasm_bindgen;

use solver_core::*;
use wasm_bindgen::prelude::*;
use js_sys::Float32Array;

// ---------- Thread pool abstraction ----------

#[cfg(feature = "rayon")]
mod rayon_adapter;

#[cfg(feature = "rayon")]
pub use rayon_adapter::initThreadPool;

#[cfg(not(feature = "rayon"))]
#[wasm_bindgen]
pub fn initThreadPool(_num_threads: usize) -> js_sys::Promise {
    js_sys::Promise::resolve(&JsValue::UNDEFINED)
}

//
// ---------- WASM-exposed API ----------
//

#[wasm_bindgen]
pub struct GameManager {
    game: PostFlopGame,
}

#[wasm_bindgen]
impl GameManager {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            game: PostFlopGame::new(),
        }
    }

    pub fn allocate_memory(&mut self, enable_compression: bool) {
        self.game.allocate_memory(enable_compression);
    }

    pub fn set_config(
        &mut self,
        range_oop: &str,
        range_ip: &str,
        board: &str,
        starting_pot: i32,
        effective_stack: i32,
        rake_percent: f64,
        rake_cap: f64,
        oop_flop_bet: &str,
        oop_flop_raise: &str,
        oop_turn_bet: &str,
        oop_turn_raise: &str,
        oop_river_bet: &str,
        oop_river_raise: &str,
        ip_flop_bet: &str,
        ip_flop_raise: &str,
        ip_turn_bet: &str,
        ip_turn_raise: &str,
        ip_river_bet: &str,
        ip_river_raise: &str,
        use_donk: bool,
        oop_turn_donk: &str,
        oop_river_donk: &str,
        add_allin_threshold: f64,
        force_allin_threshold: f64,
        merging_threshold: f64,
    ) -> Result<(), String> {
        let range_oop = range_oop.parse::<Range>().map_err(|e| format!("Invalid OOP Range: {}", e))?;
        let range_ip = range_ip.parse::<Range>().map_err(|e| format!("Invalid IP Range: {}", e))?;

        let board_chars: Vec<char> = board.chars().collect();
        let num_cards = board_chars.len() / 2;

        if num_cards < 3 {
            return Err("Board must have at least 3 cards (flop)".to_string());
        }

        let flop_str: String = board_chars[..6].iter().collect();
        let flop = flop_from_str(&flop_str).map_err(|e| format!("Invalid Flop: {}", e))?;

        let turn = if num_cards >= 4 {
            let turn_str: String = board_chars[6..8].iter().collect();
            card_from_str(&turn_str).map_err(|e| format!("Invalid Turn card: {}", e))?
        } else {
            NOT_DEALT
        };

        let river = if num_cards >= 5 {
            let river_str: String = board_chars[8..10].iter().collect();
            card_from_str(&river_str).map_err(|e| format!("Invalid River card: {}", e))?
        } else {
            NOT_DEALT
        };

        let initial_state = if num_cards >= 5 {
            BoardState::River
        } else if num_cards >= 4 {
            BoardState::Turn
        } else {
            BoardState::Flop
        };

        let card_config = CardConfig {
            range: [range_oop, range_ip],
            flop,
            turn,
            river,
        };

        let oop_flop = BetSizeOptions::try_from((oop_flop_bet, oop_flop_raise))
            .map_err(|e| format!("Invalid OOP flop bet sizes: {}", e))?;
        let ip_flop = BetSizeOptions::try_from((ip_flop_bet, ip_flop_raise))
            .map_err(|e| format!("Invalid IP flop bet sizes: {}", e))?;
        let oop_turn = BetSizeOptions::try_from((oop_turn_bet, oop_turn_raise))
            .map_err(|e| format!("Invalid OOP turn bet sizes: {}", e))?;
        let ip_turn = BetSizeOptions::try_from((ip_turn_bet, ip_turn_raise))
            .map_err(|e| format!("Invalid IP turn bet sizes: {}", e))?;
        let oop_river = BetSizeOptions::try_from((oop_river_bet, oop_river_raise))
            .map_err(|e| format!("Invalid OOP river bet sizes: {}", e))?;
        let ip_river = BetSizeOptions::try_from((ip_river_bet, ip_river_raise))
            .map_err(|e| format!("Invalid IP river bet sizes: {}", e))?;

        let turn_donk = if use_donk && !oop_turn_donk.trim().is_empty() {
            Some(DonkSizeOptions::try_from(oop_turn_donk)
                .map_err(|e| format!("Invalid turn donk sizes: {}", e))?)
        } else {
            None
        };

        let river_donk = if use_donk && !oop_river_donk.trim().is_empty() {
            Some(DonkSizeOptions::try_from(oop_river_donk)
                .map_err(|e| format!("Invalid river donk sizes: {}", e))?)
        } else {
            None
        };

        let tree_config = TreeConfig {
            initial_state,
            starting_pot,
            effective_stack,
            rake_rate: rake_percent / 100.0,
            rake_cap,
            flop_bet_sizes: [oop_flop, ip_flop],
            turn_bet_sizes: [oop_turn, ip_turn],
            river_bet_sizes: [oop_river, ip_river],
            turn_donk_sizes: turn_donk,
            river_donk_sizes: river_donk,
            add_allin_threshold,
            force_allin_threshold,
            merging_threshold,
        };

        let action_tree = ActionTree::new(tree_config).map_err(|e| format!("Failed to build tree: {}", e))?;

        self.game.update_config(card_config, action_tree).map_err(|e| format!("Failed to update config: {}", e))?;

        Ok(())
    }

    pub fn solve_step(&self, iteration: u32) {
        with_pool(|| {
            solve_step(&self.game, iteration);
        });
    }

    pub fn exploitability(&self) -> f32 {
        with_pool(|| compute_exploitability(&self.game))
    }

    pub fn finalize(&mut self) {
        with_pool(|| {
            finalize(&mut self.game);
        });
    }

    pub fn cache_normalized_weights(&mut self) {
        self.game.cache_normalized_weights();
    }

    pub fn is_terminal_node(&self) -> bool {
        self.game.is_terminal_node()
    }

    pub fn get_results(&mut self) -> Result<Float32Array, String> {
        self.game.cache_normalized_weights();

        let num_actions = if self.game.is_terminal_node() || self.game.is_chance_node() {
            0
        } else {
            self.game.available_actions().len()
        };

        let _len_oop = self.game.private_cards(0).len();
        let _len_ip = self.game.private_cards(1).len();

        let total_bet_amount = self.game.total_bet_amount();
        let pot = (self.game.starting_pot() + total_bet_amount[0] + total_bet_amount[1]) as f32;
        let eqr_base = [pot, pot];

        let is_empty = 0.0f32;

        let mut buffer: Vec<f32> = Vec::new();
        buffer.push(eqr_base[0]);
        buffer.push(eqr_base[1]);
        buffer.push(is_empty);

        buffer.extend_from_slice(self.game.weights(0));
        buffer.extend_from_slice(self.game.weights(1));
        buffer.extend_from_slice(self.game.normalized_weights(0));
        buffer.extend_from_slice(self.game.normalized_weights(1));

        if is_empty == 0.0 {
            let equity_oop = self.game.equity(0);
            let equity_ip = self.game.equity(1);
            let ev_oop = self.game.expected_values(0);
            let ev_ip = self.game.expected_values(1);

            let eqr_oop: Vec<f32> = equity_oop
                .iter()
                .zip(ev_oop.iter())
                .map(|(&eq, &ev)| if eq > 0.0 { ev / (eqr_base[0] * eq) } else { f32::NAN })
                .collect();
            let eqr_ip: Vec<f32> = equity_ip
                .iter()
                .zip(ev_ip.iter())
                .map(|(&eq, &ev)| if eq > 0.0 { ev / (eqr_base[1] * eq) } else { f32::NAN })
                .collect();

            buffer.extend_from_slice(&equity_oop);
            buffer.extend_from_slice(&equity_ip);
            buffer.extend_from_slice(&ev_oop);
            buffer.extend_from_slice(&ev_ip);
            buffer.extend_from_slice(&eqr_oop);
            buffer.extend_from_slice(&eqr_ip);
        }

        if num_actions > 0 {
            let current_player = self.game.current_player();
            let strategy = self.game.strategy();
            buffer.extend_from_slice(&strategy);

            if is_empty == 0.0 {
                let action_ev = self.game.expected_values_detail(current_player);
                buffer.extend_from_slice(&action_ev);
            }
        }

        Ok(Float32Array::from(buffer.as_slice()))
    }

    pub fn play_action(&mut self, action_index: usize) -> Result<(), String> {
        let actions = self.game.available_actions();
        if action_index >= actions.len() {
            return Err(format!("Action index {} out of range ({})", action_index, actions.len()));
        }
        self.game.play(action_index);
        Ok(())
    }

    pub fn back_to_root(&mut self) {
        self.game.back_to_root();
    }

    pub fn private_cards(&self, player: usize) -> Vec<u16> {
        self.game.private_cards(player)
            .iter()
            .map(|&(c1, c2)| (c1 as u16) | ((c2 as u16) << 8))
            .collect()
    }

    pub fn apply_history(&mut self, history: Vec<u32>) {
        let history_usize: Vec<usize> = history
            .into_iter()
            .map(|v| if v == u32::MAX { usize::MAX } else { v as usize })
            .collect();
        self.game.apply_history(&history_usize);
    }

    pub fn current_player(&self) -> String {
        if self.game.is_terminal_node() {
            "terminal".to_string()
        } else if self.game.is_chance_node() {
            "chance".to_string()
        } else {
            match self.game.current_player() {
                0 => "oop".to_string(),
                _ => "ip".to_string(),
            }
        }
    }

    pub fn num_actions(&self) -> usize {
        if self.game.is_terminal_node() || self.game.is_chance_node() {
            0
        } else {
            self.game.available_actions().len()
        }
    }

    pub fn actions_after(&mut self, append: Vec<u32>) -> String {
        let history = self.game.history().to_vec();
        let mut combined = history.clone();
        combined.extend(
            append
                .into_iter()
                .map(|v| if v == u32::MAX { usize::MAX } else { v as usize }),
        );

        self.game.apply_history(&combined);

        let result = if self.game.is_terminal_node() {
            "terminal".to_string()
        } else if self.game.is_chance_node() {
            "chance".to_string()
        } else {
            let actions = self.game.available_actions();
            let mut parts: Vec<String> = Vec::with_capacity(actions.len());
            for action in actions {
                let part = match action {
                    Action::Fold => "Fold:0".to_string(),
                    Action::Check => "Check:0".to_string(),
                    Action::Call => "Call:0".to_string(),
                    Action::Bet(amount) => format!("Bet:{amount}"),
                    Action::Raise(amount) => format!("Raise:{amount}"),
                    Action::AllIn(amount) => format!("AllIn:{amount}"),
                    Action::Chance(_) => "Chance:0".to_string(),
                    Action::None => "None:0".to_string(),
                };
                parts.push(part);
            }
            parts.join("/")
        };

        self.game.apply_history(&history);
        result
    }

    pub fn possible_cards(&self) -> u64 {
        self.game.possible_cards()
    }

    pub fn total_bet_amount(&mut self, append: Vec<u32>) -> Vec<i32> {
        let history = self.game.history().to_vec();
        let has_append = !append.is_empty();
        if has_append {
            let mut combined = history.clone();
            combined.extend(
                append
                    .iter()
                    .map(|&v| if v == u32::MAX { usize::MAX } else { v as usize }),
            );
            self.game.apply_history(&combined);
        }

        let amounts = self.game.total_bet_amount();
        let ret = vec![amounts[0], amounts[1]];

        if !history.is_empty() || has_append {
            self.game.apply_history(&history);
        }

        ret
    }

    pub fn get_chance_reports(&mut self, append: Vec<u32>, num_actions: usize) -> Result<Float32Array, String> {
        let history = self.game.history().to_vec();
        let mut combined = history.clone();
        combined.extend(
            append
                .into_iter()
                .map(|v| if v == u32::MAX { usize::MAX } else { v as usize }),
        );

        self.game.apply_history(&combined);

        let possible = self.game.possible_cards();
        let mut status = vec![0f32; 52];
        let mut combos = [vec![0f32; 52], vec![0f32; 52]];
        let mut equity = [vec![f32::NAN; 52], vec![f32::NAN; 52]];
        let mut ev = [vec![f32::NAN; 52], vec![f32::NAN; 52]];
        let mut eqr = [vec![f32::NAN; 52], vec![f32::NAN; 52]];
        let mut strategy = vec![0f32; 52 * num_actions];

        let len_oop = self.game.private_cards(0).len();
        let len_ip = self.game.private_cards(1).len();

        for card in 0..52u32 {
            let mask = 1u64 << card;
            if possible & mask == 0 {
                status[card as usize] = 0.0;
                continue;
            }

            status[card as usize] = 2.0;

            let mut history_card = combined.clone();
            history_card.push(card as usize);
            self.game.apply_history(&history_card);
            self.game.cache_normalized_weights();

            let total_bet_amount = self.game.total_bet_amount();
            let pot = (self.game.starting_pot()
                + total_bet_amount[0]
                + total_bet_amount[1]) as f32;

            for player in 0..2 {
                let weights = self.game.normalized_weights(player);
                let sum_w: f32 = weights.iter().sum();
                combos[player][card as usize] = sum_w;

                if sum_w > 0.0 {
                    let eq = self.game.equity(player);
                    let evs = self.game.expected_values(player);
                    let mut eq_sum = 0.0;
                    let mut ev_sum = 0.0;
                    for i in 0..weights.len() {
                        eq_sum += eq[i] * weights[i];
                        ev_sum += evs[i] * weights[i];
                    }
                    equity[player][card as usize] = eq_sum / sum_w;
                    ev[player][card as usize] = ev_sum / sum_w;
                    eqr[player][card as usize] = if equity[player][card as usize] > 0.0 {
                        ev[player][card as usize] / (pot * equity[player][card as usize])
                    } else {
                        f32::NAN
                    };
                } else {
                    status[card as usize] = 1.0;
                }
            }

            if num_actions > 0 && !self.game.is_terminal_node() && !self.game.is_chance_node() {
                let player = self.game.current_player();
                let (num_hands, weights) = if player == 0 {
                    (len_oop, self.game.normalized_weights(0))
                } else {
                    (len_ip, self.game.normalized_weights(1))
                };
                let sum_w: f32 = weights.iter().sum();
                if sum_w > 0.0 {
                    let strat = self.game.strategy();
                    for action in 0..num_actions {
                        let mut acc = 0.0;
                        for i in 0..num_hands {
                            acc += strat[action * num_hands + i] * weights[i];
                        }
                        strategy[action * 52 + card as usize] = acc / sum_w;
                    }
                }
            }
        }

        self.game.apply_history(&history);

        let mut buffer: Vec<f32> = Vec::new();
        buffer.extend_from_slice(&status);
        buffer.extend_from_slice(&combos[0]);
        buffer.extend_from_slice(&combos[1]);
        buffer.extend_from_slice(&equity[0]);
        buffer.extend_from_slice(&equity[1]);
        buffer.extend_from_slice(&ev[0]);
        buffer.extend_from_slice(&ev[1]);
        buffer.extend_from_slice(&eqr[0]);
        buffer.extend_from_slice(&eqr[1]);
        if num_actions > 0 {
            buffer.extend_from_slice(&strategy);
        }

        Ok(Float32Array::from(buffer.as_slice()))
    }
}

#[cfg(feature = "rayon")]
fn with_pool<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    rayon_adapter::install(f)
}

#[cfg(not(feature = "rayon"))]
fn with_pool<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    f()
}
