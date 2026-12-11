use std::array;

use crate::config::STATE_COUNT;
use crate::symbol::State;
use crate::table::Table;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    tables: [Table; STATE_COUNT],
}

impl Default for Model {
    fn default() -> Self {
        Self::from_fn(|_| Table::default())
    }
}

impl Model {
    pub fn from_fn(mut table_of: impl FnMut(State) -> Table) -> Self {
        let mut tables = array::from_fn(|_| Table::default());
        for state in State::all() {
            tables[state.index()] = table_of(state);
        }
        Self { tables }
    }

    pub fn table(&self, state: State) -> &Table {
        &self.tables[state.index()]
    }

    pub fn tables(&self) -> impl Iterator<Item = (State, &Table)> {
        State::all().map(|state| (state, self.table(state)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SYMBOL_COUNT;
    use crate::symbol::{Letter, Symbol};

    fn letter_state(c: char) -> State {
        State::Letter(Letter::from_char(c).unwrap())
    }

    #[test]
    fn default_model_has_zero_weights() {
        let model = Model::default();
        for (_, table) in model.tables() {
            assert_eq!(table, &Table::default());
        }
    }

    #[test]
    fn from_fn_stores_each_table_under_its_state() {
        let model = Model::from_fn(|state| {
            let mut weights = [0; SYMBOL_COUNT];
            weights[Symbol::End.index()] = state.index() as u64;
            Table::from_weights(weights)
        });
        assert_eq!(model.table(State::Start).weight(Symbol::End), 0);
        assert_eq!(model.table(letter_state('a')).weight(Symbol::End), 1);
        assert_eq!(model.table(letter_state('z')).weight(Symbol::End), 26);
    }

    #[test]
    fn tables_lists_every_state_in_order() {
        let states: Vec<State> = Model::default().tables().map(|(state, _)| state).collect();
        assert_eq!(states, State::all().collect::<Vec<_>>());
    }
}
