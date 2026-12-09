use crate::symbol::{State, Symbol};

/// The weights of every symbol that can follow one state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    weights: [u64; Symbol::COUNT],
}

impl Table {
    pub fn weight(&self, symbol: Symbol) -> u64 {
        self.weights[symbol.index()]
    }

    pub fn set_weight(&mut self, symbol: Symbol, weight: u64) {
        self.weights[symbol.index()] = weight;
    }

    pub fn increment(&mut self, symbol: Symbol) {
        let weight = &mut self.weights[symbol.index()];
        *weight = weight.saturating_add(1);
    }

    pub fn weights(&self) -> impl Iterator<Item = (Symbol, u64)> + '_ {
        Symbol::all().map(|symbol| (symbol, self.weight(symbol)))
    }

    pub fn is_untrained(&self) -> bool {
        self.weights.iter().all(|&weight| weight == 0)
    }
}

/// The lookup tables, one per state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    tables: [Table; State::COUNT],
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn table(&self, state: State) -> &Table {
        &self.tables[state.index()]
    }

    pub fn table_mut(&mut self, state: State) -> &mut Table {
        &mut self.tables[state.index()]
    }

    pub fn record(&mut self, state: State, next: Symbol) {
        self.table_mut(state).increment(next);
    }

    pub fn tables(&self) -> impl Iterator<Item = (State, &Table)> {
        State::all().map(|state| (state, self.table(state)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::Letter;

    #[test]
    fn new_model_is_untrained() {
        let model = Model::new();
        assert!(model.tables().all(|(_, table)| table.is_untrained()));
    }

    #[test]
    fn record_increments_one_weight() {
        let a = Letter::from_ascii(b'a').unwrap();
        let mut model = Model::new();
        model.record(State::Start, Symbol::Letter(a));
        model.record(State::Start, Symbol::Letter(a));
        model.record(State::After(a), Symbol::End);

        assert_eq!(model.table(State::Start).weight(Symbol::Letter(a)), 2);
        assert_eq!(model.table(State::Start).weight(Symbol::End), 0);
        assert_eq!(model.table(State::After(a)).weight(Symbol::End), 1);
        let trained = model
            .tables()
            .filter(|(_, table)| !table.is_untrained())
            .count();
        assert_eq!(trained, 2);
    }

    #[test]
    fn increment_saturates() {
        let mut table = Table::default();
        table.set_weight(Symbol::End, u64::MAX);
        table.increment(Symbol::End);
        assert_eq!(table.weight(Symbol::End), u64::MAX);
    }
}
